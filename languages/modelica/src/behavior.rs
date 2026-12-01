use crate::{Node, ParseResult, Parser};

const ADDITIVE: &[&str] = &["+", "-", ".+", ".-"];
const MULTIPLICATIVE: &[&str] = &["*", "/", ".*", "./"];
const RELATIONAL: &[&str] = &["<", "<=", ">", ">=", "==", "<>"];
const EXPONENTIATION: &[&str] = &["^", ".^"];

/// Parse the reference syntax used in plot curves and embedded figure markup.
pub fn parse_result_reference(resource: &str, source: &str) -> ParseResult<Node> {
    let tokens = crate::lexer::lex(resource, source)?;
    let mut parser = Parser {
        resource,
        source,
        tokens: &tokens,
        cursor: 0,
        depth: 0,
    };
    let reference = parser.result_reference()?;
    if !parser.eof() {
        return Err(parser.error("unexpected input after a result reference"));
    }
    Ok(reference)
}

impl Parser<'_> {
    pub(crate) fn expression(&mut self) -> ParseResult<Node> {
        self.nested(|parser| {
            let expression = parser.read_expression()?;
            parser.bounded_behavior(expression)
        })
    }

    fn read_expression(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        if !self.eat("if") {
            return self.simple_expression();
        }

        let mut branches = vec![self.expression_branch(start)?];
        while self.at("elseif") {
            let start = self.offset();
            self.expect("elseif")?;
            branches.push(self.expression_branch(start)?);
        }
        self.expect("else")?;
        let fallback = self.expression()?;
        Ok(Node::new("IfExpression", start)
            .children("branches", branches)
            .child("fallback", fallback)
            .finish(self))
    }

    fn expression_branch(&mut self, start: usize) -> ParseResult<Node> {
        let condition = self.expression()?;
        self.expect("then")?;
        let value = self.expression()?;
        Ok(Node::new("ExpressionBranch", start)
            .child("condition", condition)
            .child("value", value)
            .finish(self))
    }

    fn simple_expression(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let first = self.logical_or()?;
        if !self.eat(":") {
            return Ok(first);
        }
        let second = self.logical_or()?;
        let mut range = Node::new("RangeExpression", start).child("first", first);
        if self.eat(":") {
            range = range.child("step", second);
            let last = self.logical_or()?;
            Ok(range.child("last", last).finish(self))
        } else {
            Ok(range.child("last", second).finish(self))
        }
    }

    fn logical_or(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let first = self.logical_and()?;
        self.binary_chain(start, first, &["or"], Self::logical_and)
    }

    fn logical_and(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let first = self.logical_factor()?;
        self.binary_chain(start, first, &["and"], Self::logical_factor)
    }

    fn logical_factor(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        if self.eat("not") {
            let operand = self.relation()?;
            Ok(self.unary(start, "not", operand))
        } else {
            self.relation()
        }
    }

    fn relation(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let left = self.arithmetic()?;
        if let Some(operator) = self.take_operator(RELATIONAL) {
            let right = self.arithmetic()?;
            Ok(self.binary(start, operator, left, right))
        } else {
            Ok(left)
        }
    }

    fn arithmetic(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let prefix = self.take_operator(ADDITIVE);
        let term = self.term()?;
        let first = match prefix {
            Some(operator) => self.unary(start, operator, term),
            None => term,
        };
        self.binary_chain(start, first, ADDITIVE, Self::term)
    }

    fn term(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let first = self.factor()?;
        self.binary_chain(start, first, MULTIPLICATIVE, Self::factor)
    }

    fn factor(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let left = self.primary()?;
        if let Some(operator) = self.take_operator(EXPONENTIATION) {
            let right = self.primary()?;
            Ok(self.binary(start, operator, left, right))
        } else {
            Ok(left)
        }
    }

    fn binary_chain(
        &mut self,
        start: usize,
        mut left: Node,
        operators: &[&str],
        operand: fn(&mut Self) -> ParseResult<Node>,
    ) -> ParseResult<Node> {
        const MAX_OPERATORS: usize = 128;
        let mut count = 0;
        while let Some(operator) = self.take_operator(operators) {
            if count == MAX_OPERATORS {
                return Err(self.error(
                    "expression exceeds the limit of 128 operators at one precedence level",
                ));
            }
            count += 1;
            let right = operand(self)?;
            left = self.binary(start, operator, left, right);
        }
        Ok(left)
    }

    fn take_operator<'a>(&mut self, operators: &[&'a str]) -> Option<&'a str> {
        operators
            .iter()
            .copied()
            .find(|operator| self.eat(operator))
    }

    fn unary(&self, start: usize, operator: &str, operand: Node) -> Node {
        Node::new("UnaryExpression", start)
            .text("operator", operator)
            .child("operand", operand)
            .finish(self)
    }

    fn binary(&self, start: usize, operator: &str, left: Node, right: Node) -> Node {
        Node::new("BinaryExpression", start)
            .text("operator", operator)
            .child("left", left)
            .child("right", right)
            .finish(self)
    }

    fn primary(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        match self.peek() {
            "true" | "false" => {
                let value = self.eat("true");
                if !value {
                    self.expect("false")?;
                }
                Ok(Node::new("BooleanLiteral", start)
                    .flag("value", value)
                    .finish(self))
            }
            "time" => {
                self.expect("time")?;
                Ok(Node::new("TimeExpression", start).finish(self))
            }
            "end" => {
                self.expect("end")?;
                Ok(Node::new("EndExpression", start).finish(self))
            }
            "der" | "initial" | "pure" => {
                let name = self.peek().to_owned();
                self.expect(&name)?;
                let callee = Node::new("BuiltinCallee", start)
                    .text("name", name)
                    .finish(self);
                self.call_expression(start, callee)
            }
            "(" => self.parenthesized_primary(),
            "[" => self.matrix_expression(),
            "{" => self.array_expression(),
            _ if self.at_number() => self.numeric_literal(),
            _ if self.at_string() => {
                let value = self.string()?;
                Ok(Node::new("StringLiteral", start)
                    .text("spelling", value)
                    .finish(self))
            }
            _ if self.at_identifier() || self.at(".") => {
                let reference = self.component_reference()?;
                if self.at("(") {
                    self.call_expression(start, reference)
                } else {
                    Ok(reference)
                }
            }
            _ => Err(self.error("expected a Modelica expression")),
        }
    }

    fn numeric_literal(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let kind = if self.at_real() {
            "RealLiteral"
        } else {
            "IntegerLiteral"
        };
        let spelling = self.number()?;
        let mut literal = Node::new(kind, start).text("spelling", spelling);
        if self.at_identifier() && self.peek().starts_with('\'') {
            let unit_start = self.offset();
            let unit = self.identifier()?;
            if let Ok(syntax) =
                crate::units::parse_unit_at(self.resource, &unit[1..unit.len() - 1], unit_start + 1)
            {
                literal = literal.child("unitSyntax", syntax);
            }
            literal = literal.text("unit", unit);
        }
        Ok(literal.finish(self))
    }

    fn parenthesized_primary(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let base = self.output_expression_list()?;
        if self.at("[") {
            let subscripts = self.subscripts()?;
            Ok(Node::new("IndexExpression", start)
                .child("base", base)
                .child("subscripts", subscripts)
                .finish(self))
        } else if self.eat(".") {
            let member = self.identifier()?;
            Ok(Node::new("MemberExpression", start)
                .child("base", base)
                .text("member", member)
                .finish(self))
        } else {
            Ok(base)
        }
    }

    fn output_expression_list(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("(")?;
        let mut slots = Vec::new();
        if !self.at(")") {
            loop {
                let mut slot = Node::new("OutputSlot", self.offset());
                if !matches!(self.peek(), "," | ")") {
                    slot = slot.child("value", self.expression()?);
                }
                slots.push(slot.finish(self));
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        Ok(Node::new("OutputExpressionList", start)
            .children("slots", slots)
            .finish(self))
    }

    fn matrix_expression(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("[")?;
        let mut rows = Vec::new();
        loop {
            let row_start = self.offset();
            let values = self.expression_list()?;
            rows.push(
                Node::new("MatrixRow", row_start)
                    .children("values", values)
                    .finish(self),
            );
            if !self.eat(";") {
                break;
            }
        }
        self.expect("]")?;
        Ok(Node::new("MatrixExpression", start)
            .children("rows", rows)
            .finish(self))
    }

    fn array_expression(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("{")?;
        let first = self.expression()?;
        let array = if self.eat("for") {
            let indices = self.for_indices()?;
            Node::new("ArrayComprehension", start)
                .child("element", first)
                .children("indices", indices)
        } else {
            let mut elements = vec![first];
            while self.eat(",") {
                elements.push(self.expression()?);
            }
            Node::new("ArrayExpression", start).children("elements", elements)
        };
        self.expect("}")?;
        Ok(array.finish(self))
    }

    pub(crate) fn expression_list(&mut self) -> ParseResult<Vec<Node>> {
        let mut expressions = vec![self.expression()?];
        while self.eat(",") {
            expressions.push(self.expression()?);
        }
        Ok(expressions)
    }

    pub(crate) fn subscripts(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("[")?;
        let mut items = Vec::new();
        loop {
            let start = self.offset();
            let item = if self.eat(":") {
                Node::new("WholeSubscript", start)
            } else {
                Node::new("ExpressionSubscript", start).child("value", self.expression()?)
            };
            items.push(item.finish(self));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("]")?;
        Ok(Node::new("SubscriptList", start)
            .children("items", items)
            .finish(self))
    }

    pub(crate) fn component_reference(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let absolute = self.eat(".");
        let mut segments = Vec::new();
        loop {
            let start = self.offset();
            let name = self.identifier()?;
            let mut segment = Node::new("ReferenceSegment", start).text("name", name);
            if self.at("[") {
                segment = segment.child("subscripts", self.subscripts()?);
            }
            segments.push(segment.finish(self));
            if !self.eat(".") {
                break;
            }
        }
        Ok(Node::new("ComponentReference", start)
            .flag("absolute", absolute)
            .children("segments", segments)
            .finish(self))
    }

    fn result_reference(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        if !self.eat("der") {
            return self.result_reference_atom();
        }
        self.expect("(")?;
        let target = self.result_reference_atom()?;
        let mut reference = Node::new("DerivativeResultReference", start).child("target", target);
        if self.eat(",") {
            if !self.at_number() || self.at_real() {
                return Err(self.error("expected an unsigned integer derivative order"));
            }
            reference = reference.text("order", self.number()?);
        }
        self.expect(")")?;
        Ok(reference.finish(self))
    }

    fn result_reference_atom(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        if self.eat("time") {
            Ok(Node::new("TimeResultReference", start).finish(self))
        } else {
            let component = self.component_reference()?;
            Ok(Node::new("ComponentResultReference", start)
                .child("component", component)
                .finish(self))
        }
    }

    fn call_expression(&mut self, start: usize, callee: Node) -> ParseResult<Node> {
        self.expect("(")?;
        let arguments = if self.at(")") {
            Vec::new()
        } else {
            self.call_arguments()?
        };
        self.expect(")")?;
        Ok(Node::new("CallExpression", start)
            .child("callee", callee)
            .children("arguments", arguments)
            .finish(self))
    }

    fn call_arguments(&mut self) -> ParseResult<Vec<Node>> {
        if self.at_named_argument() {
            return self.named_arguments();
        }
        let start = self.offset();
        let first = self.call_argument_value()?;
        if first.kind != "PartialApplication" && self.eat("for") {
            let indices = self.for_indices()?;
            return Ok(vec![
                Node::new("ReductionArgument", start)
                    .child("expression", first)
                    .children("indices", indices)
                    .finish(self),
            ]);
        }
        let mut arguments = vec![self.positional_argument(start, first)];
        while self.eat(",") {
            if self.at_named_argument() {
                arguments.extend(self.named_arguments()?);
                break;
            }
            let start = self.offset();
            let value = self.call_argument_value()?;
            arguments.push(self.positional_argument(start, value));
        }
        Ok(arguments)
    }

    fn positional_argument(&self, start: usize, value: Node) -> Node {
        Node::new("PositionalArgument", start)
            .child("value", value)
            .finish(self)
    }

    fn at_named_argument(&self) -> bool {
        self.at_identifier() && self.peek_n(1) == "="
    }

    fn named_arguments(&mut self) -> ParseResult<Vec<Node>> {
        let mut arguments = Vec::new();
        loop {
            let start = self.offset();
            let name = self.identifier()?;
            self.expect("=")?;
            let value = self.call_argument_value()?;
            arguments.push(
                Node::new("NamedArgument", start)
                    .text("name", name)
                    .child("value", value)
                    .finish(self),
            );
            if !self.eat(",") {
                break;
            }
        }
        Ok(arguments)
    }

    fn call_argument_value(&mut self) -> ParseResult<Node> {
        if self.at("function") {
            self.nested(|parser| parser.partial_application())
        } else {
            self.expression()
        }
    }

    fn partial_application(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("function")?;
        let target = self.type_specifier()?;
        self.expect("(")?;
        let arguments = if self.at(")") {
            Vec::new()
        } else {
            self.named_arguments()?
        };
        self.expect(")")?;
        Ok(Node::new("PartialApplication", start)
            .child("target", target)
            .children("arguments", arguments)
            .finish(self))
    }

    fn for_indices(&mut self) -> ParseResult<Vec<Node>> {
        let mut indices = Vec::new();
        loop {
            let start = self.offset();
            let name = self.identifier()?;
            let mut index = Node::new("ForIndex", start).text("name", name);
            if self.eat("in") {
                index = index.child("range", self.expression()?);
            }
            indices.push(index.finish(self));
            if !self.eat(",") {
                break;
            }
        }
        Ok(indices)
    }

    pub(crate) fn equation(&mut self) -> ParseResult<Node> {
        self.nested(|parser| {
            let equation = parser.read_equation()?;
            parser.bounded_behavior(equation)
        })
    }

    fn read_equation(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let equation = match self.peek() {
            "if" => self.conditional_equation("if", "elseif", "IfEquation")?,
            "when" => self.conditional_equation("when", "elsewhen", "WhenEquation")?,
            "for" => {
                self.expect("for")?;
                let indices = self.for_indices()?;
                self.expect("loop")?;
                let equations = self.equation_body(&["end"])?;
                self.expect("end")?;
                self.expect("for")?;
                Node::new("ForEquation", start)
                    .children("indices", indices)
                    .children("equations", equations)
            }
            "connect" => self.connect_equation()?,
            _ => {
                let left = self.simple_expression()?;
                if self.eat("=") {
                    let right = self.expression()?;
                    Node::new("EqualityEquation", start)
                        .child("left", left)
                        .child("right", right)
                } else if is_procedure_call(&left) {
                    Node::new("CallEquation", start).child("call", left)
                } else {
                    return Err(self.error("expected '=' or a procedure call in an equation"));
                }
            }
        };
        self.described(equation)
    }

    pub(crate) fn connect_equation(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        self.expect("connect")?;
        self.expect("(")?;
        let left = self.component_reference()?;
        self.expect(",")?;
        let right = self.component_reference()?;
        self.expect(")")?;
        Ok(Node::new("ConnectEquation", start)
            .child("left", left)
            .child("right", right)
            .finish(self))
    }

    fn conditional_equation(
        &mut self,
        keyword: &str,
        alternative: &str,
        kind: &'static str,
    ) -> ParseResult<Node> {
        let start = self.offset();
        let mut branch_start = start;
        self.expect(keyword)?;
        let mut branches = Vec::new();
        loop {
            let condition = self.expression()?;
            self.expect("then")?;
            let equations = self.equation_body(&[alternative, "else", "end"])?;
            branches.push(
                Node::new("EquationBranch", branch_start)
                    .child("condition", condition)
                    .children("equations", equations)
                    .finish(self),
            );
            branch_start = self.offset();
            if !self.eat(alternative) {
                break;
            }
        }
        let mut equation = Node::new(kind, start).children("branches", branches);
        let else_start = self.offset();
        if keyword == "if" && self.eat("else") {
            let equations = self.equation_body(&["end"])?;
            let branch = Node::new("ElseEquationBranch", else_start)
                .children("equations", equations)
                .finish(self);
            equation = equation.child("otherwise", branch);
        }
        self.expect("end")?;
        self.expect(keyword)?;
        Ok(equation)
    }

    fn equation_body(&mut self, terminators: &[&str]) -> ParseResult<Vec<Node>> {
        let mut equations = Vec::new();
        while !terminators.contains(&self.peek()) {
            equations.push(self.equation()?);
            self.expect(";")?;
        }
        Ok(equations)
    }

    pub(crate) fn statement(&mut self) -> ParseResult<Node> {
        self.nested(|parser| {
            let statement = parser.read_statement()?;
            parser.bounded_behavior(statement)
        })
    }

    fn read_statement(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let statement = match self.peek() {
            "if" => self.conditional_statement("if", "elseif", "IfStatement")?,
            "when" => self.conditional_statement("when", "elsewhen", "WhenStatement")?,
            "for" => {
                self.expect("for")?;
                let indices = self.for_indices()?;
                let statements = self.loop_body("for")?;
                Node::new("ForStatement", start)
                    .children("indices", indices)
                    .children("statements", statements)
            }
            "while" => {
                self.expect("while")?;
                let condition = self.expression()?;
                let statements = self.loop_body("while")?;
                Node::new("WhileStatement", start)
                    .child("condition", condition)
                    .children("statements", statements)
            }
            "break" => {
                self.expect("break")?;
                Node::new("BreakStatement", start)
            }
            "return" => {
                self.expect("return")?;
                Node::new("ReturnStatement", start)
            }
            "(" => {
                let outputs = self.output_expression_list()?;
                self.expect(":=")?;
                let call_start = self.offset();
                let callee = self.component_reference()?;
                let call = self.call_expression(call_start, callee)?;
                Node::new("TupleAssignment", start)
                    .child("outputs", outputs)
                    .child("call", call)
            }
            "der" => {
                self.expect("der")?;
                self.expect("(")?;
                let target = self.component_reference()?;
                self.expect(")")?;
                self.expect(":=")?;
                let value = self.expression()?;
                Node::new("DerivativeAssignment", start)
                    .child("target", target)
                    .child("value", value)
            }
            _ => {
                let target = self.component_reference()?;
                if self.eat(":=") {
                    let value = self.expression()?;
                    Node::new("ComponentAssignment", start)
                        .child("target", target)
                        .child("value", value)
                } else {
                    let call = self.call_expression(start, target)?;
                    Node::new("CallStatement", start).child("call", call)
                }
            }
        };
        self.described(statement)
    }

    fn conditional_statement(
        &mut self,
        keyword: &str,
        alternative: &str,
        kind: &'static str,
    ) -> ParseResult<Node> {
        let start = self.offset();
        let mut branch_start = start;
        self.expect(keyword)?;
        let mut branches = Vec::new();
        loop {
            let condition = self.expression()?;
            self.expect("then")?;
            let statements = self.statement_body(&[alternative, "else", "end"])?;
            branches.push(
                Node::new("StatementBranch", branch_start)
                    .child("condition", condition)
                    .children("statements", statements)
                    .finish(self),
            );
            branch_start = self.offset();
            if !self.eat(alternative) {
                break;
            }
        }
        let mut statement = Node::new(kind, start).children("branches", branches);
        let else_start = self.offset();
        if keyword == "if" && self.eat("else") {
            let statements = self.statement_body(&["end"])?;
            let branch = Node::new("ElseStatementBranch", else_start)
                .children("statements", statements)
                .finish(self);
            statement = statement.child("otherwise", branch);
        }
        self.expect("end")?;
        self.expect(keyword)?;
        Ok(statement)
    }

    fn loop_body(&mut self, loop_kind: &str) -> ParseResult<Vec<Node>> {
        self.expect("loop")?;
        let statements = self.statement_body(&["end"])?;
        self.expect("end")?;
        self.expect(loop_kind)?;
        Ok(statements)
    }

    fn statement_body(&mut self, terminators: &[&str]) -> ParseResult<Vec<Node>> {
        let mut statements = Vec::new();
        while !terminators.contains(&self.peek()) {
            statements.push(self.statement()?);
            self.expect(";")?;
        }
        Ok(statements)
    }

    fn described(&mut self, mut node: Node) -> ParseResult<Node> {
        if let Some(description) = self.description()? {
            node = node.child("description", description);
        }
        Ok(node.finish(self))
    }

    fn bounded_behavior(&self, root: Node) -> ParseResult<Node> {
        const MAX_TREE_DEPTH: usize = 256;
        let mut pending = vec![(&root, 1)];
        while let Some((node, depth)) = pending.pop() {
            if depth > MAX_TREE_DEPTH {
                return Err(self.error("behavior tree exceeds the limit of 256 nested nodes"));
            }
            pending.extend(node.children_in_features().map(|child| (child, depth + 1)));
        }
        Ok(root)
    }
}

fn is_procedure_call(node: &Node) -> bool {
    node.kind == "CallExpression"
        && node
            .get_child("callee")
            .is_some_and(|callee| callee.kind == "ComponentReference")
}
