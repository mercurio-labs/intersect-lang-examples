use crate::{Node, ParseResult, Parser};

#[derive(Default)]
struct ElementPrefixes {
    redeclare: bool,
    final_element: bool,
    inner: bool,
    outer: bool,
    replaceable: bool,
}

impl ElementPrefixes {
    fn apply(&self, node: Node) -> Node {
        node.flag("redeclarePrefix", self.redeclare)
            .flag("finalPrefix", self.final_element)
            .flag("innerPrefix", self.inner)
            .flag("outerPrefix", self.outer)
            .flag("replaceablePrefix", self.replaceable)
    }
}

fn with_child(node: Node, feature: &'static str, child: Option<Node>) -> Node {
    match child {
        Some(child) => node.child(feature, child),
        None => node,
    }
}

fn with_text(node: Node, feature: &'static str, value: Option<String>) -> Node {
    match value {
        Some(value) => node.text(feature, value),
        None => node,
    }
}

impl Parser<'_> {
    pub(crate) fn stored_definition(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let within = if self.at("within") {
            let within_start = self.offset();
            self.expect("within")?;
            let name = self.at_identifier().then(|| self.name()).transpose()?;
            self.expect(";")?;
            Some(with_child(Node::new("WithinClause", within_start), "name", name).finish(self))
        } else {
            None
        };

        let mut classes = Vec::new();
        while !self.eof() {
            let class_start = self.offset();
            let prefixes = ElementPrefixes {
                final_element: self.eat("final"),
                ..ElementPrefixes::default()
            };
            classes.push(self.class_definition(class_start, &prefixes, true)?);
            self.expect(";")?;
        }
        Ok(
            with_child(Node::new("StoredDefinition", start), "within", within)
                .children("classes", classes)
                .finish(self),
        )
    }

    pub(crate) fn name(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let mut segments = vec![self.identifier()?];
        // A dot followed by a wildcard or group belongs to an import clause.
        while self.at(".") && !matches!(self.peek_n(1), "*" | "{") {
            self.expect(".")?;
            segments.push(self.identifier()?);
        }
        Ok(Node::new("Name", start)
            .texts("segments", segments)
            .finish(self))
    }

    pub(crate) fn type_specifier(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let absolute = self.eat(".");
        let name = self.name()?;
        Ok(Node::new("TypeSpecifier", start)
            .flag("absolute", absolute)
            .child("name", name)
            .finish(self))
    }

    pub(crate) fn description(&mut self) -> ParseResult<Option<Node>> {
        let start = self.offset();
        let string = self.description_string()?;
        let annotation = self
            .at("annotation")
            .then(|| self.annotation())
            .transpose()?;
        if string.is_none() && annotation.is_none() {
            return Ok(None);
        }
        let node = with_child(Node::new("Description", start), "string", string);
        Ok(Some(
            with_child(node, "annotation", annotation).finish(self),
        ))
    }

    fn description_string(&mut self) -> ParseResult<Option<Node>> {
        if !self.at_string() {
            return Ok(None);
        }
        let start = self.offset();
        let mut literals = vec![self.string()?];
        while self.eat("+") {
            literals.push(self.string()?);
        }
        Ok(Some(
            Node::new("DescriptionString", start)
                .texts("literals", literals)
                .finish(self),
        ))
    }

    pub(crate) fn annotation(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("annotation")?;
        Ok(Node::new("AnnotationClause", start)
            .child("modification", self.class_modification(false)?)
            .finish(self))
    }

    fn starts_class(&self) -> bool {
        matches!(
            self.peek(),
            "encapsulated"
                | "partial"
                | "class"
                | "model"
                | "operator"
                | "record"
                | "block"
                | "expandable"
                | "connector"
                | "type"
                | "package"
                | "pure"
                | "impure"
                | "function"
        )
    }

    fn take_keyword_from(&mut self, alternatives: &[&str]) -> Option<String> {
        let keyword = alternatives.iter().find(|word| self.at(word))?;
        self.eat(keyword);
        Some((*keyword).to_owned())
    }

    fn class_definition(
        &mut self,
        start: usize,
        prefixes: &ElementPrefixes,
        allow_long: bool,
    ) -> ParseResult<Node> {
        self.nested(|parser| parser.class_definition_inner(start, prefixes, allow_long))
    }

    fn class_definition_inner(
        &mut self,
        start: usize,
        prefixes: &ElementPrefixes,
        allow_long: bool,
    ) -> ParseResult<Node> {
        let encapsulated = allow_long && self.eat("encapsulated");
        let partial = self.eat("partial");
        let purity = self.take_keyword_from(&["pure", "impure"]);
        let operator = self.eat("operator");
        let expandable = !operator && purity.is_none() && self.eat("expandable");
        let restriction = if purity.is_some() {
            self.expect("function")?;
            "function".to_owned()
        } else if operator {
            self.take_keyword_from(&["record", "function"])
                .unwrap_or_else(|| "operator".to_owned())
        } else if expandable {
            self.expect("connector")?;
            "connector".to_owned()
        } else {
            self.take_keyword_from(&[
                "class",
                "model",
                "record",
                "block",
                "connector",
                "type",
                "package",
                "function",
            ])
            .ok_or_else(|| self.error("expected a class restriction"))?
        };

        let specifier_start = self.offset();
        let extends = allow_long && self.eat("extends");
        let name = self.identifier()?;
        let specifier = if !extends && self.eat("=") {
            self.short_class_specifier(specifier_start, allow_long)?
        } else if allow_long {
            self.long_class_specifier(specifier_start, extends)?
        } else {
            return Err(self.error("expected '=' in a short class definition"));
        };
        let node = prefixes.apply(Node::new("ClassDefinition", start));
        Ok(with_text(node, "purity", purity)
            .flag("encapsulated", encapsulated)
            .flag("partial", partial)
            .flag("operatorPrefix", operator && restriction != "operator")
            .flag("expandable", expandable)
            .text("restriction", restriction)
            .text("name", name)
            .child("specifier", specifier)
            .finish(self))
    }

    fn long_class_specifier(&mut self, start: usize, extends: bool) -> ParseResult<Node> {
        let mut node = if extends {
            let modification = self
                .at("(")
                .then(|| self.class_modification(false))
                .transpose()?;
            with_child(
                Node::new("ExtendedClassSpecifier", start),
                "modification",
                modification,
            )
        } else {
            Node::new("LongClassSpecifier", start)
        };
        node = with_child(node, "descriptionString", self.description_string()?);
        node = node.child("composition", self.composition()?);
        self.expect("end")?;
        Ok(node.text("closingName", self.identifier()?).finish(self))
    }

    fn short_class_specifier(&mut self, start: usize, allow_derivative: bool) -> ParseResult<Node> {
        let node = if self.eat("enumeration") {
            self.expect("(")?;
            let open = self.eat(":");
            let mut literals = Vec::new();
            if !open && !self.at(")") {
                loop {
                    let literal_start = self.offset();
                    let literal = Node::new("EnumerationLiteral", literal_start)
                        .text("name", self.identifier()?);
                    literals
                        .push(with_child(literal, "description", self.description()?).finish(self));
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            self.expect(")")?;
            Node::new("EnumerationClassSpecifier", start)
                .flag("open", open)
                .children("literals", literals)
        } else if allow_derivative && self.eat("der") {
            self.expect("(")?;
            let function_type = self.type_specifier()?;
            self.expect(",")?;
            let mut variables = vec![self.identifier()?];
            while self.eat(",") {
                variables.push(self.identifier()?);
            }
            self.expect(")")?;
            Node::new("DerivativeClassSpecifier", start)
                .child("functionType", function_type)
                .texts("variables", variables)
        } else {
            let direction = self.take_keyword_from(&["input", "output"]);
            let base_type = self.type_specifier()?;
            let dimensions = self.at("[").then(|| self.subscripts()).transpose()?;
            let modification = self
                .at("(")
                .then(|| self.class_modification(false))
                .transpose()?;
            let node = Node::new("ShortClassSpecifier", start).child("baseType", base_type);
            let node = with_text(node, "direction", direction);
            let node = with_child(node, "dimensions", dimensions);
            with_child(node, "modification", modification)
        };
        Ok(with_child(node, "description", self.description()?).finish(self))
    }

    fn composition(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let mut sections = Vec::new();
        if !self.at_composition_boundary() {
            sections.push(self.element_section(None, self.offset())?);
        }
        loop {
            let section_start = self.offset();
            if let Some(visibility) = self.take_keyword_from(&["public", "protected"]) {
                sections.push(self.element_section(Some(visibility), section_start)?);
            } else if self.at_behavior_section() {
                sections.push(self.behavior_section()?);
            } else {
                break;
            }
        }

        let external = self
            .at("external")
            .then(|| self.external_clause())
            .transpose()?;
        let annotation = if self.at("annotation") {
            let annotation = self.annotation()?;
            self.expect(";")?;
            Some(annotation)
        } else {
            None
        };
        let node = Node::new("Composition", start).children("sections", sections);
        let node = with_child(node, "external", external);
        Ok(with_child(node, "annotation", annotation).finish(self))
    }

    fn at_behavior_section(&self) -> bool {
        matches!(self.peek(), "equation" | "algorithm")
            || (self.at("initial") && matches!(self.peek_n(1), "equation" | "algorithm"))
    }

    fn at_composition_boundary(&self) -> bool {
        self.eof()
            || matches!(
                self.peek(),
                "public" | "protected" | "external" | "annotation" | "end"
            )
            || self.at_behavior_section()
    }

    fn element_section(&mut self, visibility: Option<String>, start: usize) -> ParseResult<Node> {
        let mut elements = Vec::new();
        while !self.at_composition_boundary() {
            elements.push(self.element()?);
            self.expect(";")?;
        }
        Ok(
            with_text(Node::new("ElementSection", start), "visibility", visibility)
                .children("elements", elements)
                .finish(self),
        )
    }

    fn behavior_section(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let initial = self.eat("initial");
        let equation = self.eat("equation");
        let (kind, feature) = if equation {
            ("EquationSection", "equations")
        } else {
            self.expect("algorithm")?;
            ("AlgorithmSection", "statements")
        };
        let mut items = Vec::new();
        while !self.at_composition_boundary() {
            items.push(if equation {
                self.equation()?
            } else {
                self.statement()?
            });
            self.expect(";")?;
        }
        Ok(Node::new(kind, start)
            .flag("initial", initial)
            .children(feature, items)
            .finish(self))
    }

    fn external_clause(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("external")?;
        let language = self.at_string().then(|| self.string()).transpose()?;
        let call = if self.at(".") || self.at_identifier() {
            Some(self.external_call()?)
        } else {
            None
        };
        let annotation = self
            .at("annotation")
            .then(|| self.annotation())
            .transpose()?;
        self.expect(";")?;
        let node = with_text(Node::new("ExternalClause", start), "language", language);
        let node = with_child(node, "call", call);
        Ok(with_child(node, "annotation", annotation).finish(self))
    }

    fn external_call(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let output = if self.at_identifier() && self.peek_n(1) == "(" {
            None
        } else {
            let output = self.component_reference()?;
            self.expect("=")?;
            Some(output)
        };
        let function = self.identifier()?;
        self.expect("(")?;
        let arguments = if self.at(")") {
            Vec::new()
        } else {
            self.expression_list()?
        };
        self.expect(")")?;
        Ok(
            with_child(Node::new("ExternalFunctionCall", start), "output", output)
                .text("function", function)
                .children("arguments", arguments)
                .finish(self),
        )
    }

    fn element(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        if self.at("import") {
            return self.import_clause();
        }
        if self.at("extends") {
            return self.extends_clause();
        }
        let prefixes = ElementPrefixes {
            redeclare: self.eat("redeclare"),
            final_element: self.eat("final"),
            inner: self.eat("inner"),
            outer: self.eat("outer"),
            replaceable: self.eat("replaceable"),
        };
        self.declared_element(start, &prefixes, false)
    }

    fn declared_element(
        &mut self,
        start: usize,
        prefixes: &ElementPrefixes,
        single: bool,
    ) -> ParseResult<Node> {
        let mut node = if self.starts_class() {
            self.class_definition(start, prefixes, !single)?
        } else {
            self.component_clause(start, prefixes, single)?
        };
        if prefixes.replaceable && self.at("constrainedby") {
            node = node.child("constraint", self.constraining_clause(!single)?);
        }
        Ok(node.finish(self))
    }

    fn import_clause(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("import")?;
        let alias = if self.at_identifier() && self.peek_n(1) == "=" {
            let alias = self.identifier()?;
            self.expect("=")?;
            Some(alias)
        } else {
            None
        };
        let path = self.name()?;
        let mut selected_names = Vec::new();
        let mut wildcard = false;
        if alias.is_none() {
            wildcard = self.eat(".*");
            if !wildcard && self.eat(".") {
                if self.eat("*") {
                    wildcard = true;
                } else {
                    self.expect("{")?;
                    selected_names.push(self.identifier()?);
                    while self.eat(",") {
                        selected_names.push(self.identifier()?);
                    }
                    self.expect("}")?;
                }
            }
        }
        let node = Node::new("ImportClause", start)
            .child("path", path)
            .flag("wildcard", wildcard)
            .texts("selectedNames", selected_names);
        let node = with_text(node, "alias", alias);
        Ok(with_child(node, "description", self.description()?).finish(self))
    }

    fn extends_clause(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("extends")?;
        let base_type = self.type_specifier()?;
        let modification = self
            .at("(")
            .then(|| self.class_modification(true))
            .transpose()?;
        let annotation = self
            .at("annotation")
            .then(|| self.annotation())
            .transpose()?;
        let node = Node::new("ExtendsClause", start).child("baseType", base_type);
        let node = with_child(node, "modification", modification);
        Ok(with_child(node, "annotation", annotation).finish(self))
    }

    fn constraining_clause(&mut self, allow_description: bool) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("constrainedby")?;
        let base_type = self.type_specifier()?;
        let modification = self
            .at("(")
            .then(|| self.class_modification(false))
            .transpose()?;
        let description = if allow_description {
            self.description()?
        } else {
            None
        };
        let node = Node::new("ConstrainingClause", start).child("baseType", base_type);
        let node = with_child(node, "modification", modification);
        Ok(with_child(node, "description", description).finish(self))
    }

    fn component_clause(
        &mut self,
        start: usize,
        prefixes: &ElementPrefixes,
        single: bool,
    ) -> ParseResult<Node> {
        let connector_prefix = self.take_keyword_from(&["flow", "stream"]);
        let variability = self.take_keyword_from(&["discrete", "parameter", "constant"]);
        let direction = self.take_keyword_from(&["input", "output"]);
        let type_specifier = self.type_specifier()?;
        let dimensions = (!single && self.at("["))
            .then(|| self.subscripts())
            .transpose()?;
        let mut components = vec![self.component_declaration(single)?];
        while !single && self.eat(",") {
            components.push(self.component_declaration(false)?);
        }
        let node = prefixes.apply(Node::new("ComponentClause", start));
        let node = with_text(node, "connectorPrefix", connector_prefix);
        let node = with_text(node, "variability", variability);
        let node = with_text(node, "direction", direction);
        Ok(with_child(node, "dimensions", dimensions)
            .child("typeSpecifier", type_specifier)
            .children("components", components)
            .finish(self))
    }

    fn component_declaration(&mut self, single: bool) -> ParseResult<Node> {
        let start = self.offset();
        let name = self.identifier()?;
        let dimensions = self.at("[").then(|| self.subscripts()).transpose()?;
        let modification = matches!(self.peek(), "(" | "=")
            .then(|| self.modification())
            .transpose()?;
        let condition = (!single && self.eat("if"))
            .then(|| self.expression())
            .transpose()?;
        let node = Node::new("ComponentDeclaration", start).text("name", name);
        let node = with_child(node, "dimensions", dimensions);
        let node = with_child(node, "modification", modification);
        let node = with_child(node, "condition", condition);
        Ok(with_child(node, "description", self.description()?).finish(self))
    }

    fn modification(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let class = self
            .at("(")
            .then(|| self.class_modification(false))
            .transpose()?;
        let value = if self.eat("=") {
            let value_start = self.offset();
            let value = if self.eat("break") {
                Node::new("BreakModificationValue", value_start)
            } else {
                Node::new("ExpressionModificationValue", value_start)
                    .child("expression", self.expression()?)
            };
            Some(value.finish(self))
        } else {
            None
        };
        let node = with_child(Node::new("Modification", start), "classModification", class);
        Ok(with_child(node, "value", value).finish(self))
    }

    fn class_modification(&mut self, inheritance: bool) -> ParseResult<Node> {
        self.nested(|parser| parser.class_modification_inner(inheritance))
    }

    fn class_modification_inner(&mut self, inheritance: bool) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("(")?;
        let mut arguments = Vec::new();
        if !self.at(")") {
            loop {
                arguments.push(if inheritance && self.at("break") {
                    self.inheritance_modification()?
                } else {
                    self.argument()?
                });
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        let kind = if inheritance {
            "ClassOrInheritanceModification"
        } else {
            "ClassModification"
        };
        Ok(Node::new(kind, start)
            .children("arguments", arguments)
            .finish(self))
    }

    fn inheritance_modification(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("break")?;
        let node = if self.at("connect") {
            Node::new("BreakConnectModification", start)
                .child("connection", self.connect_equation()?)
        } else {
            Node::new("BreakElementModification", start).text("name", self.identifier()?)
        };
        Ok(node.finish(self))
    }

    fn argument(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let redeclare = self.eat("redeclare");
        let each = self.eat("each");
        let final_argument = self.eat("final");
        let declaration_start = self.offset();
        let replaceable = self.eat("replaceable");
        let node = if redeclare || replaceable {
            let prefixes = ElementPrefixes {
                replaceable,
                ..ElementPrefixes::default()
            };
            let declaration = self.declared_element(declaration_start, &prefixes, true)?;
            let kind = if redeclare {
                "RedeclarationArgument"
            } else {
                "ReplaceableArgument"
            };
            Node::new(kind, start).child("declaration", declaration)
        } else {
            let name = self.name()?;
            let modification = matches!(self.peek(), "(" | "=")
                .then(|| self.modification())
                .transpose()?;
            let node = Node::new("ElementModification", start).child("name", name);
            let node = with_child(node, "modification", modification);
            with_child(node, "descriptionString", self.description_string()?)
        };
        Ok(node
            .flag("eachPrefix", each)
            .flag("finalPrefix", final_argument)
            .finish(self))
    }
}
