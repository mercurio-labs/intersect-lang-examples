use crate::{Analysis, BindingStatus, Document, Feature, Location, Node, analyze};
use intersect_model::{
    api::ModelEdit,
    compile_rcore_at,
    definitions::scalars::int64_wire,
    rcore::{RcoreError, RcoreModel, RcorePackage},
    storage::ModelRead,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, RcoreError>;

pub const ANALYSIS_RESOURCE: &str = "urn:intersect:modelica:3.7:analysis";

pub const METAMODEL: &str = include_str!("../language/modelica.rcore");

pub fn compile_metamodel() -> Result<RcorePackage> {
    compile_rcore_at("urn:intersect:modelica:3.7:modelica.rcore", METAMODEL)
}

/// Materialize authored containment and values as a validated Intersect model.
/// Resource URIs must be distinct. Declaration analysis is available separately.
pub fn to_intersect(package: &RcorePackage, documents: &[Document]) -> Result<RcoreModel> {
    build_model(package, documents, None)
}

/// Materialize a project and its analysis. Authored objects and computed bindings
/// occupy distinct resources, so each stored definition can be emitted independently.
pub fn to_linked_intersect(
    package: &RcorePackage,
    documents: &[Document],
) -> Result<(RcoreModel, Analysis)> {
    let analysis = analyze(documents);
    let model = build_model(package, documents, Some(&analysis))?;
    Ok((model, analysis))
}

fn build_model(
    package: &RcorePackage,
    documents: &[Document],
    analysis: Option<&Analysis>,
) -> Result<RcoreModel> {
    let mut model = package.new_model()?;
    let mut resources = HashSet::new();
    let mut pending = Materialization::default();
    if analysis.is_some() {
        resources.insert(ANALYSIS_RESOURCE);
        pending.sites = Some(HashMap::new());
    }
    for (document_index, document) in documents.iter().enumerate() {
        if !resources.insert(document.resource()) {
            return Err(format!("Duplicate Modelica resource {}", document.resource()).into());
        }
        let mut count = 0;
        pending.node(
            &mut model,
            document.root(),
            document.resource(),
            document_index,
            &mut count,
        )?;
    }
    if let Some(analysis) = analysis {
        pending.analysis(&mut model, analysis)?;
    }
    let edits: Vec<_> = pending
        .objects
        .iter_mut()
        .flat_map(|(id, fields)| {
            fields
                .drain(..)
                .map(|(name, value)| (id.as_str(), name, value))
        })
        .collect();
    model.set_many(&edits)?;
    model.validate()?;
    Ok(model)
}

type PendingObject<'a> = (String, Vec<(&'a str, Value)>);
type Site<'a> = (&'a str, &'a str, usize, usize);

#[derive(Default)]
struct Materialization<'a> {
    objects: Vec<PendingObject<'a>>,
    sites: Option<HashMap<Site<'a>, String>>,
}

impl<'a> Materialization<'a> {
    fn node(
        &mut self,
        model: &mut RcoreModel,
        node: &'a Node,
        resource: &'a str,
        document: usize,
        count: &mut usize,
    ) -> Result<String> {
        let id = format!("mo:{document}:{}", *count);
        *count += 1;
        model.create(&id, &node.kind, resource)?;
        if let Some(sites) = &mut self.sites
            && matches!(
                node.kind.as_str(),
                "TypeSpecifier"
                    | "ComponentReference"
                    | "ImportClause"
                    | "ClassDefinition"
                    | "ComponentDeclaration"
                    | "EnumerationLiteral"
                    | "ForIndex"
            )
        {
            let site = (resource, node.kind.as_str(), node.span.start, node.span.end);
            if sites.insert(site, id.clone()).is_some() {
                return Err(format!("Duplicate Modelica binding site {site:?}").into());
            }
        }
        let mut fields = vec![
            ("spanStart", span_wire(node.span.start)?),
            ("spanEnd", span_wire(node.span.end)?),
        ];
        for (name, value) in node.features() {
            let payload = match value {
                Feature::Text(text) => json!(text),
                Feature::Flag(flag) => json!(flag),
                Feature::Texts(texts) => json!(texts),
                Feature::Child(child) => {
                    Value::String(self.node(model, child, resource, document, count)?)
                }
                Feature::Children(children) => Value::Array(
                    children
                        .iter()
                        .map(|child| {
                            self.node(model, child, resource, document, count)
                                .map(Value::String)
                        })
                        .collect::<Result<Vec<_>>>()?,
                ),
            };
            fields.push((name.as_str(), payload));
        }
        self.objects.push((id.clone(), fields));
        Ok(id)
    }

    fn analysis(&mut self, model: &mut RcoreModel, analysis: &Analysis) -> Result<()> {
        let statuses = model
            .schema()
            .enumerations
            .values()
            .find(|enumeration| enumeration.name() == "BindingKind")
            .ok_or_else(|| RcoreError::Model("Modelica BindingKind enumeration is missing".into()))?
            .clone();
        let root = "mo:analysis";
        model.create(root, "BindingAnalysis", ANALYSIS_RESOURCE)?;
        let mut children = Vec::new();
        for (index, binding) in analysis.bindings.iter().enumerate() {
            let id = format!("{root}:{index}");
            model.create(&id, "DeclarationBinding", ANALYSIS_RESOURCE)?;
            let mut fields = vec![
                ("source", self.site(&binding.reference)?),
                ("path", json!(binding.path)),
            ];
            let status = match &binding.resolution {
                BindingStatus::Resolved(declaration) => {
                    fields.push(("target", self.site(&declaration.location)?));
                    "Resolved"
                }
                BindingStatus::Builtin(detail) => {
                    fields.push(("detail", json!(detail)));
                    "Builtin"
                }
                BindingStatus::Deferred(detail) => {
                    fields.push(("detail", json!(detail)));
                    "Deferred"
                }
                BindingStatus::Missing => "Missing",
                BindingStatus::Ambiguous => "Ambiguous",
            };
            fields.push(("status", json!(statuses.parse(status)?)));
            self.objects.push((id.clone(), fields));
            children.push(Value::String(id));
        }
        self.objects
            .push((root.into(), vec![("bindings", Value::Array(children))]));
        Ok(())
    }

    fn site(&self, location: &Location) -> Result<Value> {
        let key = (
            location.resource.as_str(),
            location.classifier.as_str(),
            location.span.start,
            location.span.end,
        );
        self.sites
            .as_ref()
            .and_then(|sites| sites.get(&key))
            .cloned()
            .map(Value::String)
            .ok_or_else(|| format!("Missing Modelica binding site {location:?}").into())
    }
}

fn span_wire(offset: usize) -> Result<Value> {
    Ok(int64_wire(
        i64::try_from(offset).map_err(|error| error.to_string())?,
    ))
}

/// Read one authored stored definition from an Intersect resource.
/// Changes made through Intersect's model API are visible to the text writer.
pub fn from_intersect(model: &RcoreModel, resource: &str) -> Result<Node> {
    model.validate()?;
    let view = model
        .resource_view(resource)?
        .ok_or_else(|| format!("No Modelica resource {resource}"))?;
    let [root] = view.roots() else {
        return Err(format!("Expected one stored definition in {resource}").into());
    };
    let node = project_node(model, root, 0)?;
    if node.kind != "StoredDefinition" {
        return Err(format!(
            "Expected StoredDefinition in {resource}, found {}",
            node.kind
        )
        .into());
    }
    Ok(node)
}

fn project_node(model: &RcoreModel, id: &str, depth: usize) -> Result<Node> {
    if depth >= 512 {
        return Err(format!("Modelica containment exceeds 512 levels at {id}").into());
    }
    let element = model
        .get(id)?
        .ok_or_else(|| format!("Missing Modelica object {id}"))?;
    let schema = model.schema();
    let class = &schema
        .declarations
        .get(&element.class)
        .ok_or_else(|| format!("Unknown Modelica classifier {}", element.class))?
        .name;
    let fields = schema.features(&element.class)?;
    let mut node = Node::new(class, offset(&element.values, "spanStart")?);
    node.span.end = offset(&element.values, "spanEnd")?;
    if node.span.end < node.span.start {
        return Err(format!("Invalid source span for {id}").into());
    }
    for (name, value) in element.values {
        if value.is_null() || matches!(name.as_str(), "spanStart" | "spanEnd") {
            continue;
        }
        let feature = fields
            .get(&name)
            .ok_or_else(|| format!("Unknown feature {class}.{name}"))?;
        if let Some(projected) = project_feature(model, feature, value, depth + 1)? {
            node.features.insert(name, projected);
        }
    }
    Ok(node)
}

fn project_feature(
    model: &RcoreModel,
    feature: &intersect_model::definitions::schema::Feature,
    value: Value,
    depth: usize,
) -> Result<Option<Feature>> {
    let unexpected = || format!("Unexpected value for {}", feature.name);
    match value {
        Value::Bool(true) if !feature.reference => Ok(Some(Feature::Flag(true))),
        Value::Bool(false) if !feature.reference => Ok(None),
        Value::String(text) if feature.containment => Ok(Some(Feature::Child(Box::new(
            project_node(model, &text, depth)?,
        )))),
        Value::String(text) if !feature.reference => Ok(Some(Feature::Text(text))),
        Value::Array(values) if values.is_empty() => Ok(None),
        Value::Array(values) if feature.containment => {
            let children = values
                .iter()
                .map(|value| project_node(model, value.as_str().ok_or_else(unexpected)?, depth))
                .collect::<Result<Vec<_>>>()?;
            Ok(Some(Feature::Children(children)))
        }
        Value::Array(values) if !feature.reference => {
            let texts = values
                .into_iter()
                .map(|value| match value {
                    Value::String(text) => Ok(text),
                    _ => Err(unexpected()),
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(Some(Feature::Texts(texts)))
        }
        _ => Err(unexpected().into()),
    }
}

fn offset(values: &std::collections::BTreeMap<String, Value>, name: &str) -> Result<usize> {
    values
        .get(name)
        .and_then(|offset| offset.get("value"))
        .and_then(Value::as_str)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| format!("Invalid Modelica offset {name}").into())
}
