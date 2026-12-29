use crate::usf_content::scales::PocScale;

/// Content identity for one recursively generated cube region, independent
/// of its chart hash or whether its ECS realization is currently resident.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CubeRecipePath {
    root_procedure_id: String,
    scale: PocScale,
    face_keys: Vec<u8>,
}

impl CubeRecipePath {
    pub fn root(root_procedure_id: impl Into<String>, scale: PocScale) -> Self {
        Self {
            root_procedure_id: root_procedure_id.into(),
            scale,
            face_keys: Vec::new(),
        }
    }

    pub fn child(&self, face_key: u8, scale: PocScale) -> Option<Self> {
        if face_key >= 6 || self.scale.label().checked_sub(1) != Some(scale.label()) {
            return None;
        }
        let mut face_keys = self.face_keys.clone();
        face_keys.push(face_key);
        Some(Self {
            root_procedure_id: self.root_procedure_id.clone(),
            scale,
            face_keys,
        })
    }

    pub fn root_procedure_id(&self) -> &str {
        &self.root_procedure_id
    }

    pub const fn scale(&self) -> PocScale {
        self.scale
    }

    pub fn face_keys(&self) -> &[u8] {
        &self.face_keys
    }
}
