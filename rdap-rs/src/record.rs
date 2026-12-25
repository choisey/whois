use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The parts of an RDAP domain object (RFC 9083, section 5.3) that we display.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub ldh_name: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub events: Vec<Event>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub nameservers: Vec<Nameserver>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub entities: Vec<Entity>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    #[serde(rename = "eventAction")]
    pub action: String,
    #[serde(rename = "eventDate")]
    pub timestamp: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nameserver {
    pub ldh_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    #[serde(default, deserialize_with = "null_as_default")]
    pub roles: Vec<String>,
    #[serde(default)]
    vcard_array: Value,
}

impl Record {
    pub fn from_json(json: &Map<String, Value>) -> serde_json::Result<Self> {
        Self::deserialize(json)
    }

    /// The `YYYY-MM-DD` part of the first event with the given action.
    pub fn event_date(&self, action: &str) -> Option<&str> {
        self.events
            .iter()
            .find(|e| e.action == action)
            .and_then(|e| e.timestamp.get(..10))
    }
}

impl Entity {
    /// The formatted name (`fn`) from the entity's jCard, which is shaped
    /// `["vcard", [[name, params, type, value], ...]]` (RFC 7095).
    pub fn name(&self) -> Option<&str> {
        self.vcard_array
            .get(1)?
            .as_array()?
            .iter()
            .find(|property| property[0] == "fn")?[3]
            .as_str()
            .filter(|name| !name.is_empty())
    }
}

/// Some servers send `null` where the RFC says to omit the member.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Option::deserialize(deserializer).map(Option::unwrap_or_default)
}
