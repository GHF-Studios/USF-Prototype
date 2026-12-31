//! Deliberately empty startup state for checking scale charts without content.
use crate::usf_content::PocUniverseDefinition;

pub fn definition() -> PocUniverseDefinition {
    PocUniverseDefinition::new(None)
}
