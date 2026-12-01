use crate::{
    Diagnostic, Document, Feature, Node, Span,
    lexer::{RESERVED_TYPES, identifier_key},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Path = Vec<String>;
type Symbols<'a> = BTreeMap<Path, Vec<Symbol<'a>>>;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Location {
    pub resource: String,
    pub span: Span,
    pub classifier: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Declaration {
    pub path: Vec<String>,
    pub location: Location,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "status", content = "detail", rename_all = "snake_case")]
pub enum BindingStatus {
    Resolved(Declaration),
    Builtin(String),
    Deferred(&'static str),
    Missing,
    Ambiguous,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Binding {
    pub reference: Location,
    pub path: Vec<String>,
    pub resolution: BindingStatus,
}

#[derive(Debug, Default, Serialize)]
pub struct Analysis {
    pub declarations: Vec<Declaration>,
    pub bindings: Vec<Binding>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Copy)]
struct Symbol<'a> {
    resource: &'a str,
    node: &'a Node,
    owner: Option<&'a Node>,
    protected: bool,
}

impl Symbol<'_> {
    fn declaration(self, path: Path) -> Declaration {
        Declaration {
            path,
            location: location(self.resource, self.node),
        }
    }
}

#[derive(Default)]
struct Index<'a> {
    symbols: Symbols<'a>,
    scopes: BTreeMap<Path, Scope<'a>>,
}

#[derive(Default)]
struct Scope<'a> {
    imports: Vec<&'a Node>,
    bases: Vec<&'a Node>,
    extends_inherited_class: bool,
    encapsulated: bool,
}

#[derive(Clone)]
enum Lookup {
    Found(Path),
    Builtin(String),
    Deferred,
    Missing,
    Ambiguous,
    Inaccessible,
}

pub fn analyze(documents: &[Document]) -> Analysis {
    let mut index = Index::default();
    let mut result = Analysis::default();
    let mut resources = BTreeSet::new();
    for document in documents {
        if !resources.insert(document.resource()) {
            result.diagnostics.push(diagnostic(
                document.resource(),
                document.root(),
                "duplicate-resource",
                "the same resource URI occurs more than once in the project",
            ));
            continue;
        }
        let namespace = namespace(document);
        let root = document.root();
        for class in root.get_children("classes") {
            index.class(document.resource(), &namespace, class, false, &mut result);
        }
    }

    for (path, symbols) in &index.symbols {
        result.declarations.extend(
            symbols
                .iter()
                .map(|symbol| symbol.declaration(path.clone())),
        );
        if symbols.len() > 1 {
            for symbol in symbols.iter().skip(1) {
                result.diagnostics.push(diagnostic(
                    symbol.resource,
                    symbol.node,
                    "duplicate-declaration",
                    format!("`{}` is already declared in this scope", path.join(".")),
                ));
            }
        }
    }

    for document in documents {
        let scope = namespace(document);
        let mut walker = Walker {
            index: &index,
            result: &mut result,
            resource: document.resource(),
            locals: Vec::new(),
        };
        for class in document.root().get_children("classes") {
            walker.walk(class, &scope, Context::default());
        }
    }
    result
}

impl<'a> Index<'a> {
    fn insert(&mut self, path: Path, symbol: Symbol<'a>) {
        self.symbols.entry(path).or_default().push(symbol);
    }

    fn class(
        &mut self,
        resource: &'a str,
        parent: &[String],
        class: &'a Node,
        protected: bool,
        result: &mut Analysis,
    ) {
        let name = class.get_text("name").expect("class has a name");
        check_declaration_name(result, resource, class, name);
        let path = append(parent, &identifier_key(name));
        self.insert(
            path.clone(),
            Symbol {
                resource,
                node: class,
                owner: None,
                protected,
            },
        );
        let specifier = class.get_child("specifier").expect("class has a specifier");
        if let Some(closing) = specifier.get_text("closingName")
            && identifier_key(name) != identifier_key(closing)
        {
            result.diagnostics.push(diagnostic(
                resource,
                specifier,
                "end-name",
                format!("closing name `{closing}` must match `{name}`"),
            ));
        }
        let mut scope = Scope {
            extends_inherited_class: specifier.kind == "ExtendedClassSpecifier",
            encapsulated: class.get_flag("encapsulated"),
            ..Scope::default()
        };
        for literal in specifier.get_children("literals") {
            let name = literal
                .get_text("name")
                .expect("enumeration literal has a name");
            check_declaration_name(result, resource, literal, name);
            self.insert(
                append(&path, &identifier_key(name)),
                Symbol {
                    resource,
                    node: literal,
                    owner: None,
                    protected: false,
                },
            );
        }
        if let Some(composition) = specifier.get_child("composition") {
            for section in composition.get_children("sections") {
                let protected = section.get_text("visibility") == Some("protected");
                for element in section.get_children("elements") {
                    match element.kind.as_str() {
                        "ClassDefinition" => {
                            self.class(resource, &path, element, protected, result)
                        }
                        "ComponentClause" => {
                            for component in element.get_children("components") {
                                let name =
                                    component.get_text("name").expect("component has a name");
                                check_declaration_name(result, resource, component, name);
                                self.insert(
                                    append(&path, &identifier_key(name)),
                                    Symbol {
                                        resource,
                                        node: component,
                                        owner: Some(element),
                                        protected,
                                    },
                                );
                            }
                        }
                        "ImportClause" => scope.imports.push(element),
                        "ExtendsClause" => scope
                            .bases
                            .push(element.get_child("baseType").expect("extends has base")),
                        _ => {}
                    }
                }
            }
        }
        if let Some(base) = specifier.get_child("baseType") {
            scope.bases.push(base);
        }
        self.scopes.insert(path, scope);
    }

    fn direct(&self, path: Path) -> Lookup {
        match self.symbols.get(&path).map(Vec::len) {
            Some(1) => Lookup::Found(path),
            Some(_) => Lookup::Ambiguous,
            None => {
                // A stored definition can be analyzed without the enclosing package file.
                let is_namespace = self
                    .symbols
                    .range(path.clone()..)
                    .next()
                    .is_some_and(|(candidate, _)| candidate.starts_with(&path));
                if is_namespace {
                    Lookup::Found(path)
                } else {
                    Lookup::Missing
                }
            }
        }
    }

    fn lookup(
        &self,
        scope: &[String],
        names: &[String],
        absolute: bool,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let Some((first, rest)) = names.split_first() else {
            return Lookup::Missing;
        };
        let mut head = Lookup::Missing;
        let mut encapsulated = false;
        if !absolute {
            for depth in (1..=scope.len()).rev() {
                let enclosing = &scope[..depth];
                head = self.member(enclosing, first, true, visiting);
                if !matches!(head, Lookup::Missing) {
                    break;
                }
                if self
                    .scopes
                    .get(enclosing)
                    .is_some_and(|scope| scope.encapsulated)
                {
                    encapsulated = true;
                    break;
                }
            }
        }
        if matches!(head, Lookup::Missing) {
            if !encapsulated {
                head = self.direct(vec![first.clone()]);
            }
            if matches!(head, Lookup::Missing) && builtin(first) {
                head = Lookup::Builtin(first.clone());
            }
        }
        self.follow(head, rest, visiting)
    }

    fn base_lookup(
        &self,
        scope: &[String],
        base: &Node,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let (names, absolute) = type_path(base);
        let Some((first, rest)) = names.split_first() else {
            return Lookup::Missing;
        };
        if absolute {
            return self.lookup(&[], &names, true, visiting);
        }
        let Some(info) = self.scopes.get(scope) else {
            return Lookup::Missing;
        };
        let mut current = self.direct(append(scope, first));
        if matches!(current, Lookup::Missing) {
            current = self.imports(info, first, false, visiting);
        }
        if matches!(current, Lookup::Missing) {
            current = self.imports(info, first, true, visiting);
        }
        if !matches!(current, Lookup::Missing) {
            return self.follow(current, rest, visiting);
        }
        if info.encapsulated {
            return if builtin(first) {
                self.follow(Lookup::Builtin(first.clone()), rest, visiting)
            } else {
                Lookup::Missing
            };
        }
        self.lookup(
            &scope[..scope.len().saturating_sub(1)],
            &names,
            false,
            visiting,
        )
    }

    fn follow(
        &self,
        mut head: Lookup,
        tail: &[String],
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        for name in tail {
            head = match head {
                Lookup::Found(path) => {
                    if let Some(owner) = self.symbols.get(&path).and_then(|s| s[0].owner) {
                        if owner.get_flag("replaceablePrefix") || owner.get_flag("outerPrefix") {
                            return Lookup::Deferred;
                        }
                        let Some(type_specifier) = owner.get_child("typeSpecifier") else {
                            return Lookup::Deferred;
                        };
                        let declaration_scope = &path[..path.len() - 1];
                        let (ty_path, absolute) = type_path(type_specifier);
                        match self.lookup(declaration_scope, &ty_path, absolute, visiting) {
                            Lookup::Found(class) => self.qualified_member(&class, name, visiting),
                            Lookup::Builtin(kind) if builtin_member(&kind, name) => {
                                Lookup::Builtin(format!("{kind}.{name}"))
                            }
                            _ => Lookup::Deferred,
                        }
                    } else {
                        self.qualified_member(&path, name, visiting)
                    }
                }
                Lookup::Builtin(kind) if builtin_member(&kind, name) => {
                    Lookup::Builtin(format!("{kind}.{name}"))
                }
                Lookup::Builtin(_) => Lookup::Missing,
                lookup => lookup,
            };
        }
        head
    }

    fn qualified_member(
        &self,
        scope: &[String],
        name: &str,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let found = self.member(scope, name, false, visiting);
        if let Lookup::Found(path) = &found
            && self
                .symbols
                .get(path)
                .is_some_and(|items| items[0].protected)
        {
            return Lookup::Inaccessible;
        }
        if matches!(found, Lookup::Missing)
            && self
                .symbols
                .get(scope)
                .is_some_and(|items| items[0].node.get_flag("expandable"))
        {
            return Lookup::Deferred;
        }
        found
    }

    fn member(
        &self,
        scope: &[String],
        name: &str,
        imports: bool,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let direct = self.direct(append(scope, name));
        if !matches!(direct, Lookup::Missing) {
            return direct;
        }
        let Some(info) = self.scopes.get(scope) else {
            return Lookup::Missing;
        };
        if visiting.len() >= 128 {
            return Lookup::Deferred;
        }
        let key = (scope.to_vec(), name.to_owned());
        if !visiting.insert(key.clone()) {
            return Lookup::Deferred;
        }
        let result = self.other_members(scope, info, name, imports, visiting);
        visiting.remove(&key);
        result
    }

    fn other_members(
        &self,
        scope: &[String],
        info: &Scope<'_>,
        name: &str,
        imports: bool,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let mut inherited = Lookup::Missing;
        let mut base_pending = false;
        for base in &info.bases {
            match self.base_lookup(scope, base, visiting) {
                Lookup::Found(target) if target == scope => base_pending = true,
                Lookup::Found(target) => {
                    inherited = combine(inherited, self.member(&target, name, false, visiting));
                }
                Lookup::Builtin(_) => {}
                _ => base_pending = true,
            }
        }
        if info.extends_inherited_class {
            match self.inherited_base_class(scope, visiting) {
                Lookup::Found(target) => {
                    inherited = combine(inherited, self.member(&target, name, false, visiting));
                }
                Lookup::Ambiguous => return Lookup::Deferred,
                _ => base_pending = true,
            }
        }
        if matches!(inherited, Lookup::Ambiguous) {
            // Independently inherited declarations may become identical after
            // modification. That determination requires effective classes.
            return Lookup::Deferred;
        }
        if !matches!(inherited, Lookup::Missing | Lookup::Deferred) {
            return inherited;
        }
        if imports {
            let explicit = self.imports(info, name, false, visiting);
            if !matches!(explicit, Lookup::Missing) {
                return explicit;
            }
            let wildcard = self.imports(info, name, true, visiting);
            if !matches!(wildcard, Lookup::Missing) {
                return wildcard;
            }
        }
        if base_pending || matches!(inherited, Lookup::Deferred) {
            Lookup::Deferred
        } else {
            Lookup::Missing
        }
    }

    fn inherited_base_class(
        &self,
        scope: &[String],
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let Some((name, parent)) = scope.split_last() else {
            return Lookup::Missing;
        };
        let Some(parent_scope) = self.scopes.get(parent) else {
            return Lookup::Missing;
        };
        let mut inherited = Lookup::Missing;
        for base in &parent_scope.bases {
            if let Lookup::Found(target) = self.base_lookup(parent, base, visiting)
                && target != scope
                && target != parent
            {
                inherited = combine(inherited, self.member(&target, name, false, visiting));
            }
        }
        inherited
    }

    fn imports(
        &self,
        scope: &Scope<'_>,
        name: &str,
        wildcard: bool,
        visiting: &mut BTreeSet<(Path, String)>,
    ) -> Lookup {
        let mut found = Lookup::Missing;
        for import in &scope.imports {
            if import.get_flag("wildcard") != wildcard {
                continue;
            }
            let path = import_path(import);
            let selections = import.get_texts("selectedNames");
            let imported = if wildcard || selections.iter().any(|it| identifier_key(it) == name) {
                append(&path, name)
            } else if selections.is_empty()
                && import
                    .get_text("alias")
                    .map(identifier_key)
                    .or_else(|| path.last().cloned())
                    .as_deref()
                    == Some(name)
            {
                path
            } else {
                continue;
            };
            let candidate = self.lookup(&[], &imported, true, visiting);
            if wildcard && matches!(candidate, Lookup::Inaccessible) {
                continue;
            }
            found = combine(found, candidate);
        }
        found
    }
}

fn combine(left: Lookup, right: Lookup) -> Lookup {
    match (left, right) {
        (Lookup::Missing | Lookup::Deferred, right) if !matches!(right, Lookup::Missing) => right,
        (left, Lookup::Missing | Lookup::Deferred) => left,
        (Lookup::Found(left), Lookup::Found(right)) if left == right => Lookup::Found(left),
        (Lookup::Builtin(left), Lookup::Builtin(right)) if left == right => Lookup::Builtin(left),
        _ => Lookup::Ambiguous,
    }
}

#[derive(Clone, Copy, Default)]
struct Context<'a> {
    class: Option<&'a Node>,
    annotation: bool,
    subscript: bool,
    loop_body: bool,
    function: bool,
}

struct Walker<'a, 'r> {
    index: &'r Index<'a>,
    result: &'r mut Analysis,
    resource: &'a str,
    locals: Vec<Symbol<'a>>,
}

impl<'a> Walker<'a, '_> {
    fn walk(&mut self, node: &'a Node, scope: &[String], mut context: Context<'a>) {
        let class_scope;
        let scope = if node.kind == "ClassDefinition" {
            let name = node.get_text("name").expect("class has a name");
            class_scope = append(scope, &identifier_key(name));
            let restriction = node.get_text("restriction");
            if (restriction == Some("operator")
                || node.get_flag("operatorPrefix") && restriction == Some("function"))
                && !context.class.is_some_and(|parent| {
                    parent.get_text("restriction") == Some("record")
                        && parent.get_flag("operatorPrefix")
                })
            {
                self.report(
                    node,
                    "operator-context",
                    "an operator must be declared directly inside an operator record",
                );
            }
            context.class = Some(node);
            context.function = restriction == Some("function");
            context.loop_body = false;
            class_scope.as_slice()
        } else {
            scope
        };
        self.check_class_context(node, context);
        match node.kind.as_str() {
            "AnnotationClause" => context.annotation = true,
            "SubscriptList" => context.subscript = true,
            "TypeSpecifier" if !context.annotation => {
                let (path, absolute) = type_path(node);
                self.reference(node, path, absolute, scope, true);
            }
            "ComponentReference" if !context.annotation => {
                let path = node
                    .get_children("segments")
                    .iter()
                    .filter_map(|segment| segment.get_text("name"))
                    .map(identifier_key)
                    .collect();
                self.reference(node, path, node.get_flag("absolute"), scope, false);
            }
            "ImportClause" => {
                let path = import_path(node);
                let selected = node.get_texts("selectedNames");
                if selected.is_empty() {
                    self.reference(node, path, true, &[], false);
                } else {
                    for item in selected {
                        self.reference(
                            node,
                            append(&path, &identifier_key(item)),
                            true,
                            &[],
                            false,
                        );
                    }
                }
            }
            "IntegerLiteral" | "RealLiteral"
                if node.get_text("unit").is_some() && node.get_child("unitSyntax").is_none() =>
            {
                self.report(
                    node,
                    "invalid-unit",
                    "invalid unit expression in a numeric literal",
                );
            }
            "EndExpression" if !context.subscript => {
                self.report(node, "end-subscript", "`end` is only valid in a subscript");
            }
            "BreakStatement" if !context.loop_body => {
                self.report(node, "break-context", "`break` is only valid inside a loop");
            }
            "ReturnStatement" if !context.function => {
                self.report(
                    node,
                    "return-context",
                    "`return` is only valid in a function",
                );
            }
            _ => {}
        }
        let local_count = self.locals.len();
        for index in node.get_children("indices") {
            self.walk(index, scope, context);
            if let Some(name) = index.get_text("name") {
                check_declaration_name(self.result, self.resource, index, name);
            }
            self.locals.push(Symbol {
                resource: self.resource,
                node: index,
                owner: None,
                protected: false,
            });
        }
        for (feature, value) in node.features() {
            if feature == "indices" {
                continue;
            }
            let mut child_context = context;
            if matches!(node.kind.as_str(), "ForStatement" | "WhileStatement")
                && feature == "statements"
            {
                child_context.loop_body = true;
            }
            let child_scope = if node.kind == "ShortClassSpecifier"
                && feature == "modification"
                && context
                    .class
                    .is_some_and(|class| !class.get_flag("encapsulated"))
            {
                &scope[..scope.len().saturating_sub(1)]
            } else {
                scope
            };
            match value {
                Feature::Child(child) => self.walk(child, child_scope, child_context),
                Feature::Children(children) => {
                    for child in children {
                        self.walk(child, child_scope, child_context);
                    }
                }
                _ => {}
            }
        }
        self.locals.truncate(local_count);
    }

    fn check_class_context(&mut self, node: &Node, context: Context<'_>) {
        let restriction = context
            .class
            .and_then(|class| class.get_text("restriction"));
        let public_sections_only = matches!(restriction, Some("record" | "connector"));
        match node.kind.as_str() {
            "EquationSection"
                if public_sections_only
                    || matches!(
                        restriction,
                        Some("function" | "package" | "type" | "operator")
                    ) =>
            {
                self.report(
                    node,
                    "equation-section",
                    "an equation section is forbidden in this class",
                );
            }
            "AlgorithmSection"
                if public_sections_only
                    || matches!(restriction, Some("package" | "type" | "operator")) =>
            {
                self.report(
                    node,
                    "algorithm-section",
                    "an algorithm section is forbidden in this class",
                );
            }
            "ElementSection"
                if public_sections_only && node.get_text("visibility") == Some("protected") =>
            {
                self.report(
                    node,
                    "protected-section",
                    "only public element sections are allowed in this class",
                );
            }
            "ExternalClause" if !context.function => {
                self.report(
                    node,
                    "external-context",
                    "an external declaration requires a function",
                );
            }
            "ComponentClause"
                if restriction == Some("package")
                    && node.get_text("variability") != Some("constant") =>
            {
                self.report(
                    node,
                    "package-component",
                    "a package component must be constant",
                );
            }
            "ComponentClause"
                if public_sections_only
                    && (node.get_flag("innerPrefix")
                        || node.get_flag("outerPrefix")
                        || restriction == Some("record")
                            && (node.get_text("connectorPrefix").is_some()
                                || node.get_text("direction").is_some())) =>
            {
                self.report(
                    node,
                    "component-prefix",
                    "a component prefix is forbidden in this class",
                );
            }
            _ => {}
        }
    }

    fn reference(
        &mut self,
        node: &Node,
        path: Path,
        absolute: bool,
        scope: &[String],
        class_only: bool,
    ) {
        if path.is_empty() {
            return;
        }
        let local = if absolute || class_only {
            None
        } else {
            self.locals.iter().rev().find(|local| {
                local.node.get_text("name").map(identifier_key).as_ref() == path.first()
            })
        };
        let lookup = if let Some(local) = local {
            if path.len() == 1 {
                BindingStatus::Resolved(local.declaration(path.clone()))
            } else {
                BindingStatus::Deferred("iterator member")
            }
        } else {
            let mut visiting = BTreeSet::new();
            let is_base = self
                .index
                .scopes
                .get(scope)
                .is_some_and(|info| info.bases.iter().any(|base| std::ptr::eq(*base, node)));
            let lookup = if is_base {
                self.index.base_lookup(scope, node, &mut visiting)
            } else {
                self.index.lookup(scope, &path, absolute, &mut visiting)
            };
            match lookup {
                Lookup::Found(target) => {
                    if let Some(symbol) = self.index.symbols.get(&target).map(|items| items[0]) {
                        if class_only && symbol.node.kind != "ClassDefinition" {
                            self.report(
                                node,
                                "expected-class",
                                format!("`{}` does not refer to a class", path.join(".")),
                            );
                        }
                        if symbol
                            .owner
                            .is_some_and(|owner| owner.get_flag("outerPrefix"))
                            || symbol.node.get_flag("outerPrefix")
                        {
                            BindingStatus::Deferred("outer declaration requires an instance")
                        } else {
                            BindingStatus::Resolved(symbol.declaration(target))
                        }
                    } else {
                        BindingStatus::Deferred("enclosing package declaration was not loaded")
                    }
                }
                Lookup::Builtin(name) => {
                    if class_only && !builtin_class(&name) {
                        self.report(
                            node,
                            "expected-class",
                            format!("`{name}` does not refer to a class"),
                        );
                    }
                    BindingStatus::Builtin(name)
                }
                Lookup::Deferred => {
                    BindingStatus::Deferred("lookup requires inheritance or instance context")
                }
                Lookup::Missing => {
                    self.report(
                        node,
                        "unresolved-name",
                        format!("cannot resolve `{}`", path.join(".")),
                    );
                    BindingStatus::Missing
                }
                Lookup::Inaccessible => {
                    self.report(
                        node,
                        "protected-access",
                        format!(
                            "`{}` accesses a protected declaration through dot notation",
                            path.join(".")
                        ),
                    );
                    BindingStatus::Missing
                }
                Lookup::Ambiguous => {
                    self.report(
                        node,
                        "ambiguous-name",
                        format!("`{}` resolves to multiple declarations", path.join(".")),
                    );
                    BindingStatus::Ambiguous
                }
            }
        };
        self.result.bindings.push(Binding {
            reference: location(self.resource, node),
            path,
            resolution: lookup,
        });
    }

    fn report(&mut self, node: &Node, code: &'static str, message: impl Into<String>) {
        self.result
            .diagnostics
            .push(diagnostic(self.resource, node, code, message));
    }
}

fn namespace(document: &Document) -> Path {
    document
        .root()
        .get_child("within")
        .and_then(|within| within.get_child("name"))
        .map_or_else(Vec::new, name_segments)
}

fn append(path: &[String], name: &str) -> Path {
    path.iter()
        .cloned()
        .chain(std::iter::once(name.to_owned()))
        .collect()
}

fn type_path(node: &Node) -> (Path, bool) {
    let names = node.get_child("name").map_or_else(Vec::new, name_segments);
    (names, node.get_flag("absolute"))
}

fn import_path(node: &Node) -> Path {
    node.get_child("path").map_or_else(Vec::new, name_segments)
}

fn name_segments(node: &Node) -> Path {
    node.get_texts("segments")
        .iter()
        .map(|name| identifier_key(name))
        .collect()
}

fn check_declaration_name(result: &mut Analysis, resource: &str, node: &Node, name: &str) {
    if RESERVED_TYPES.contains(&name) {
        result.diagnostics.push(diagnostic(
            resource,
            node,
            "reserved-type-name",
            format!("`{name}` is a reserved type name"),
        ));
    }
}

fn diagnostic(
    resource: &str,
    node: &Node,
    code: &'static str,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic {
        resource: resource.into(),
        span: node.span,
        code,
        message: message.into(),
    }
}

fn location(resource: &str, node: &Node) -> Location {
    Location {
        resource: resource.into(),
        span: node.span,
        classifier: node.kind.clone(),
    }
}

fn builtin_class(name: &str) -> bool {
    RESERVED_TYPES.contains(&name)
        || matches!(
            name,
            "Clock" | "ExternalObject" | "StateSelect" | "AssertionLevel" | "Connections"
        )
}

fn builtin(name: &str) -> bool {
    builtin_class(name)
        || matches!(
            name,
            "abs"
                | "sign"
                | "sqrt"
                | "nthRoot"
                | "div"
                | "mod"
                | "rem"
                | "ceil"
                | "floor"
                | "integer"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "sinh"
                | "cosh"
                | "tanh"
                | "exp"
                | "log"
                | "log10"
                | "homotopy"
                | "semiLinear"
                | "actualStream"
                | "inStream"
                | "spatialDistribution"
                | "delay"
                | "cardinality"
                | "noEvent"
                | "smooth"
                | "sample"
                | "pre"
                | "edge"
                | "change"
                | "terminal"
                | "reinit"
                | "assert"
                | "terminate"
                | "ndims"
                | "size"
                | "scalar"
                | "vector"
                | "matrix"
                | "identity"
                | "diagonal"
                | "zeros"
                | "ones"
                | "fill"
                | "linspace"
                | "min"
                | "max"
                | "sum"
                | "product"
                | "transpose"
                | "outerProduct"
                | "symmetric"
                | "cross"
                | "skew"
                | "cat"
                | "array"
                | "hold"
                | "previous"
                | "interval"
                | "subSample"
                | "superSample"
                | "shiftSample"
                | "backSample"
                | "firstTick"
                | "noClock"
                | "transition"
                | "initialState"
                | "activeState"
                | "ticksInState"
                | "timeInState"
                | "getInstanceName"
        )
}

fn builtin_member(kind: &str, member: &str) -> bool {
    match kind {
        "StateSelect" => matches!(member, "never" | "avoid" | "default" | "prefer" | "always"),
        "AssertionLevel" => matches!(member, "warning" | "error"),
        "Connections" => matches!(
            member,
            "branch"
                | "root"
                | "potentialRoot"
                | "isRoot"
                | "rooted"
                | "uniqueRoot"
                | "uniqueRootIndices"
        ),
        "Real" | "Integer" | "Boolean" | "String" => matches!(
            member,
            "start"
                | "fixed"
                | "quantity"
                | "unit"
                | "displayUnit"
                | "min"
                | "max"
                | "nominal"
                | "stateSelect"
                | "unbounded"
        ),
        _ => false,
    }
}
