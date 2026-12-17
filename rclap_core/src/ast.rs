use std::ops::Deref;

use toml::Value;

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Spec {
    pub toml_tag_name: String,
    pub id: String,
    pub field_type: String,
    pub doc: Option<String>,
    pub variant: GenericSpec,
    pub name: String,
    pub optional: bool,
    pub secret: bool,
}
#[derive(serde::Deserialize, Clone, Debug)]
pub enum GenericSpec {
    FieldSpec(Field),
    SubtypeSpec(SubField),
    ExternalSpec(ExternalStruct),
    EnumSpec(EnumField),
    VecSpec(VecField),
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Field {
    pub default: Option<String>,
    pub env: Option<String>,
    pub long_arg: Option<String>,
    pub short_arg: Option<char>,
    pub optional: bool,
    pub is_secret: bool,
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct SubField(pub Vec<Spec>);
impl Deref for SubField {
    type Target = Vec<Spec>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
#[derive(serde::Deserialize, Clone, Debug)]
pub struct ExternalStruct {
    pub long_arg: Option<String>,
    pub short_arg: Option<char>,
}
#[derive(serde::Deserialize, Clone, Debug)]
pub struct EnumField {
    pub env: Option<String>,
    pub long_arg: Option<String>,
    pub short_arg: Option<char>,
    pub optional: bool,
    pub enum_name: String,
    pub variants: Vec<String>,
    pub default: Option<String>,
    pub case_sensitive: bool,
    /// `enum = "[Name]"`: the field is `Vec<Name>` and defaults come from `vec_default`.
    #[serde(default)]
    pub is_vec: bool,
    #[serde(default)]
    pub vec_default: Option<Vec<String>>,
}
impl EnumField {
    /// Rust identifier generated for an inline variant: `workload_identity` -> `WorkloadIdentity`.
    /// The TOML string itself stays the accepted CLI/env value.
    #[must_use]
    pub fn variant_ident(variant: &str) -> String {
        crate::utils::to_pascal_case(variant)
    }

    /// Resolves a default value to the Rust variant identifier it refers to.
    /// Inline enums match it against `variants` (ignoring case unless `case_sensitive`);
    /// external enums (no `variants`) use the value verbatim, e.g. `r#type`.
    #[must_use]
    pub fn default_ident(&self, value: &str) -> Option<String> {
        let value = value.trim();
        if self.variants.is_empty() {
            return Some(value.to_string());
        }
        self.variants
            .iter()
            .find(|v| {
                if self.case_sensitive {
                    v.as_str() == value
                } else {
                    v.eq_ignore_ascii_case(value)
                }
            })
            .map(|v| Self::variant_ident(v))
    }
}
#[derive(serde::Deserialize, Clone, Debug)]
pub struct VecField {
    pub default: Option<Value>,
    pub env: Option<String>,
    pub long_arg: Option<String>,
    pub short_arg: Option<char>,
    pub optional: bool,
}
impl Spec {
    #[must_use]
    pub fn new(
        toml_tag_name: String,
        id: String,
        field_type: String,
        doc: Option<String>,
        variant: GenericSpec,
    ) -> Self {
        let name = toml_tag_name.clone();
        let optional = match &variant {
            GenericSpec::FieldSpec(f) => f.optional,
            GenericSpec::SubtypeSpec { .. } => false,
            GenericSpec::ExternalSpec(_) => false,
            GenericSpec::EnumSpec(f) => f.optional,
            GenericSpec::VecSpec(f) => f.optional,
        };
        let secret = match &variant {
            GenericSpec::FieldSpec(f) => f.is_secret,
            GenericSpec::SubtypeSpec { .. } => false,
            GenericSpec::ExternalSpec(_) => false,
            GenericSpec::EnumSpec(_) => false,
            GenericSpec::VecSpec(_) => false,
        };
        Self {
            toml_tag_name,
            id,
            field_type,
            doc,
            variant,
            name,
            optional,
            secret,
        }
    }
}
