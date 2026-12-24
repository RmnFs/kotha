//! The three Bangla models Kotha can run on this device.
//!
//! They are listed here rather than in `catalog/catalog.json`. That file is
//! generated from Handy's Hugging Face account, so regenerating it would drop
//! them, and every model in it is offered for English.
//!
//! The files live in `models/bangla/`. Kotha and older versions of it scan
//! `models/` for models to offer for English, but not the folders inside it.

use crate::managers::model::{EngineType, ModelInfo, ModelSource};
use serde::{Deserialize, Serialize};
use specta::Type;

/// Folder inside the models folder that holds the Bangla files.
const FOLDER: &str = "bangla";
const FLEX_REPO: &str = "rmnfs/kotha-bangla-flex";
const FLEX_REVISION: &str = "86b9bab8a67ebb8545c8e6617e1bcd0acdd96035";
const SRAVAANI_REPO: &str = "rmnfs/kotha-bangla-sravaani";
const SRAVAANI_REVISION: &str = "58e43782322464d5666aa1bc8ec39cec0898c053";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BanglaLocalModel {
    /// Recommended: writes both scripts by itself.
    #[default]
    FlexSmall,
    /// The same model, less compressed.
    FlexFull,
    /// Fastest. Writes Bangla script only, and may miss words.
    Sravaani,
}

/// The exact file to download. The sizes and hashes are the trust anchor: a
/// file that does not match is deleted.
pub(crate) struct ModelFile {
    /// Id in the model manager and in the download events.
    pub id: &'static str,
    pub filename: &'static str,
    pub size_bytes: u64,
    pub sha256: &'static str,
    repo: &'static str,
    revision: &'static str,
}

impl ModelFile {
    pub(crate) fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.filename
        )
    }

    /// Path inside the models folder.
    pub(crate) fn relative_path(&self) -> String {
        format!("{FOLDER}/{}", self.filename)
    }
}

impl BanglaLocalModel {
    pub const ALL: [Self; 3] = [Self::FlexSmall, Self::FlexFull, Self::Sravaani];

    pub(crate) fn file(self) -> &'static ModelFile {
        match self {
            Self::FlexSmall => &ModelFile {
                id: "bangla-flex-small",
                filename: "kotha-bangla-flex-Q4_K_M.gguf",
                size_bytes: 891_219_552,
                sha256: "5dd8e93e7eaec5aab91b261e7f055be27e7295378aceef2ee3d955085a833d4d",
                repo: FLEX_REPO,
                revision: FLEX_REVISION,
            },
            Self::FlexFull => &ModelFile {
                id: "bangla-flex-full",
                filename: "kotha-bangla-flex-Q8_0.gguf",
                size_bytes: 1_410_457_312,
                sha256: "bfeb826f11e457c381d016a2837bdf7b9372a444bcfcca0352d2d0bf6aad2683",
                repo: FLEX_REPO,
                revision: FLEX_REVISION,
            },
            Self::Sravaani => &ModelFile {
                id: "bangla-sravaani",
                filename: "kotha-bangla-sravaani-Q8_0.gguf",
                size_bytes: 540_186_656,
                sha256: "f32246b266b1927f225ae0ed7d03c60f7caf9e2d184f6f5f5a55a1eeba94e3b7",
                repo: SRAVAANI_REPO,
                revision: SRAVAANI_REVISION,
            },
        }
    }

    pub(crate) fn id(self) -> &'static str {
        self.file().id
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.id() == id)
    }

    /// Whether the model can write English letters without an online service.
    pub(crate) fn writes_english_letters(self) -> bool {
        match self {
            Self::FlexSmall | Self::FlexFull => true,
            Self::Sravaani => false,
        }
    }

    /// The longest piece of audio the model transcribes reliably, or `None`
    /// when it can take a whole recording. Flex drops words from long audio
    /// without reporting an error.
    pub(crate) fn max_piece_seconds(self) -> Option<usize> {
        match self {
            Self::FlexSmall | Self::FlexFull => Some(30),
            Self::Sravaani => None,
        }
    }

    /// The entry the model manager uses to download, find and delete the file.
    /// It never reaches the English model lists; see
    /// `ModelManager::get_available_models`.
    pub(crate) fn to_model_info(self) -> ModelInfo {
        let file = self.file();
        ModelInfo {
            id: file.id.to_string(),
            name: file.id.to_string(),
            description: String::new(),
            filename: file.relative_path(),
            source: ModelSource::Url {
                url: file.url(),
                sha256: Some(file.sha256.to_string()),
            },
            size_mb: file.size_bytes / (1024 * 1024),
            is_downloaded: false,
            is_downloading: false,
            partial_size: 0,
            is_directory: false,
            engine_type: EngineType::TranscribeCpp,
            accuracy_score: 0.0,
            speed_score: 0.0,
            supports_translation: false,
            is_recommended: false,
            supported_languages: vec!["bn".to_string()],
            supports_language_selection: false,
            is_custom: false,
            supports_streaming: false,
            supports_language_detection: false,
        }
    }
}

/// Whether a model manager id belongs to Bangla, and so must stay out of
/// everything that chooses or lists English models.
pub(crate) fn is_bangla_model(id: &str) -> bool {
    BanglaLocalModel::from_id(id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_model_is_pinned_to_an_exact_file() {
        for model in BanglaLocalModel::ALL {
            let file = model.file();
            assert_eq!(file.sha256.len(), 64, "{model:?}");
            assert!(file.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert_eq!(file.revision.len(), 40, "{model:?}");
            assert!(file.size_bytes > 500_000_000, "{model:?}");
            assert_eq!(
                file.url(),
                format!(
                    "https://huggingface.co/{}/resolve/{}/{}",
                    file.repo, file.revision, file.filename
                )
            );
        }
    }

    #[test]
    fn ids_and_files_are_unique_and_round_trip() {
        let ids: HashSet<_> = BanglaLocalModel::ALL.map(|m| m.id()).into();
        let files: HashSet<_> = BanglaLocalModel::ALL.map(|m| m.file().filename).into();
        assert_eq!((ids.len(), files.len()), (3, 3));
        for model in BanglaLocalModel::ALL {
            assert_eq!(BanglaLocalModel::from_id(model.id()), Some(model));
        }
        assert!(!is_bangla_model("canary-180m-flash"));
    }

    #[test]
    fn ids_never_clash_with_the_english_catalog() {
        for descriptor in crate::catalog::CATALOG.iter() {
            assert!(!is_bangla_model(&descriptor.id));
        }
    }

    #[test]
    fn files_go_into_a_folder_the_english_scan_skips() {
        for model in BanglaLocalModel::ALL {
            assert!(model.to_model_info().filename.starts_with("bangla/"));
        }
    }

    #[test]
    fn saved_names_are_stable() {
        let names = BanglaLocalModel::ALL.map(|m| serde_json::to_value(m).unwrap());
        assert_eq!(names, ["flex_small", "flex_full", "sravaani"]);
        assert_eq!(BanglaLocalModel::default(), BanglaLocalModel::FlexSmall);
    }

    #[test]
    fn only_flex_writes_english_letters_and_needs_short_pieces() {
        for model in [BanglaLocalModel::FlexSmall, BanglaLocalModel::FlexFull] {
            assert!(model.writes_english_letters());
            assert_eq!(model.max_piece_seconds(), Some(30));
        }
        assert!(!BanglaLocalModel::Sravaani.writes_english_letters());
        assert_eq!(BanglaLocalModel::Sravaani.max_piece_seconds(), None);
    }
}
