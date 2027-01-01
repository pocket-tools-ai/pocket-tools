mod io;
pub(crate) mod layout;
pub(crate) mod lineage;

use std::collections::{BTreeMap, BTreeSet};

use iroh_blobs::format::collection::Collection;
use serde::{Deserialize, Serialize};

use crate::{
    BundleHash, ExternalDomain, ExternalDomainPurpose, ManifestTranslation, PreferredLanguages,
    Problem, RulesHash, Tool, ToolError, ToolLanguage, ToolTexts, ToolToRepair, compile, tool_name,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolBundle {
    files: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub icon: String,
    /// The only ones it may connect to, if the person lets them, and why it
    /// needs each.
    #[serde(
        rename = "externalDomains",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub external_domains: BTreeMap<ExternalDomain, ExternalDomainPurpose>,
    /// Those of `queries/` that the person's other tools can call. The rest are
    /// only for this one.
    #[serde(
        rename = "exportedQueries",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub exported_queries: BTreeSet<String>,
    /// As `exportedQueries`, of `mutations/`.
    #[serde(
        rename = "exportedMutations",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub exported_mutations: BTreeSet<String>,
    /// The one it was made in, which `name` and the purposes are in. None in
    /// a tool that can't be translated: its texts are in its code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<ToolLanguage>,
    /// Every other language it has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<ToolLanguage, ManifestTranslation>,
}

impl Manifest {
    pub fn languages(&self) -> impl Iterator<Item = &ToolLanguage> {
        self.language.iter().chain(self.translations.keys())
    }

    /// The first of those the person prefers that the tool has, or else the
    /// one it was made in.
    pub fn language_for(&self, preferred: &PreferredLanguages) -> Option<&ToolLanguage> {
        preferred
            .iter()
            .find_map(|preferred| {
                self.languages()
                    .find(|language| language.is_exactly(preferred))
                    .or_else(|| {
                        self.languages()
                            .find(|language| language.serves_who_reads(preferred))
                    })
            })
            .or(self.language.as_ref())
    }

    fn translation_for(&self, preferred: &PreferredLanguages) -> Option<&ManifestTranslation> {
        self.translations.get(self.language_for(preferred)?)
    }

    pub fn name_for(&self, preferred: &PreferredLanguages) -> &str {
        self.translation_for(preferred)
            .and_then(|translation| translation.name.as_ref())
            .unwrap_or(&self.name)
    }

    /// As if it had been made in the language it has for them, and no other.
    pub fn in_language_for(&self, preferred: &PreferredLanguages) -> Manifest {
        let mut external_domains = self.external_domains.clone();
        if let Some(translation) = self.translation_for(preferred) {
            // Only those it lists: a translation lets the tool go nowhere else.
            for (domain, purpose) in &mut external_domains {
                if let Some(translated) = translation.external_domain_purposes.get(domain) {
                    *purpose = translated.clone();
                }
            }
        }
        Manifest {
            name: self.name_for(preferred).to_string(),
            icon: self.icon.clone(),
            external_domains,
            exported_queries: self.exported_queries.clone(),
            exported_mutations: self.exported_mutations.clone(),
            language: self.language_for(preferred).cloned(),
            translations: BTreeMap::new(),
        }
    }

    /// Its translations are of the old name, so they go with it.
    pub fn renamed(mut self, name: &str) -> Self {
        if self.name != name {
            self.name = name.to_string();
            for translation in self.translations.values_mut() {
                translation.name = None;
            }
        }
        self
    }

    /// Of a manifest that may say things this app doesn't know, or say them wrong: the person
    /// still has to tell which tool it is.
    pub fn name_and_icon_in(manifest: &[u8]) -> Option<Manifest> {
        #[derive(Deserialize)]
        struct NameAndIcon {
            name: String,
            #[serde(default)]
            icon: serde_json::Value,
        }
        let NameAndIcon { name, icon } = serde_json::from_slice(manifest).ok()?;
        Some(Manifest {
            name: tool_name(&name)?,
            icon: icon.as_str().unwrap_or_default().to_string(),
            external_domains: BTreeMap::new(),
            exported_queries: BTreeSet::new(),
            exported_mutations: BTreeSet::new(),
            language: None,
            translations: BTreeMap::new(),
        })
    }
}

#[derive(thiserror::Error, Debug)]
pub enum BundleError {
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("the zip unpacks to more than {0} bytes")]
    TooLarge(u64),
    #[error("the zip is not readable: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl ToolBundle {
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, BundleError> {
        if let Some(outside) = files
            .keys()
            .find(|path| !layout::is_plain_relative_path(path))
        {
            return Err(BundleError::OutsideTheTool(outside.clone()));
        }
        Ok(ToolBundle { files })
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    pub fn ui_file(&self, path: &str) -> Option<&Vec<u8>> {
        self.files.get(&layout::ui_path(path))
    }

    /// Unchecked, unlike a compiled tool's.
    pub fn manifest(&self) -> Result<Manifest, Problem> {
        layout::read_manifest(&self.files).map_err(|kind| Problem::new(layout::MANIFEST_PATH, kind))
    }

    /// Also of a manifest that `manifest` can't read.
    pub fn name_and_icon(&self) -> Option<Manifest> {
        Manifest::name_and_icon_in(self.files.get(layout::MANIFEST_PATH)?)
    }

    /// Unchecked too, and without them if they can't be read.
    pub fn texts_for(&self, preferred: &PreferredLanguages) -> Result<ToolTexts, Problem> {
        let manifest = self.manifest()?;
        let translation = manifest.language_for(preferred).and_then(|language| {
            layout::parse_json(&self.files, &layout::translation_path(language)).ok()
        });
        Ok(ToolTexts::new(&manifest, preferred, translation))
    }

    pub fn scenarios(&self) -> Option<&Vec<u8>> {
        self.files.get(layout::SCENARIOS_PATH)
    }

    pub fn compile(self) -> Result<Tool, ToolError> {
        compile::compile(self)
    }

    /// Fails when no edit could make it work again.
    pub fn compile_for_repair(self) -> Result<ToolToRepair, ToolError> {
        compile::compile_for_repair(self)
    }

    /// The hash of the iroh-blobs collection these files make.
    pub fn hash(&self) -> BundleHash {
        let collection: Collection = self
            .files
            .iter()
            .map(|(path, contents)| (path.clone(), iroh_blobs::Hash::new(contents)))
            .collect();
        let root = collection
            .to_blobs()
            .last()
            .expect("a collection always has its root");
        BundleHash::from(*iroh_blobs::Hash::new(&root).as_bytes())
    }

    pub fn rules_hash(&self) -> RulesHash {
        layout::rules_hash(&layout::rules_files(&self.files))
    }
}
