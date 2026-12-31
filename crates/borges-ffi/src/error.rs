use borges::model::RecordName;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("another type is already registered as {name}")]
    NameTaken { name: &'static str },
    #[error("nothing is registered as {name}")]
    UnknownName { name: String },
    #[error("the type of this {name} record isn't registered")]
    UnknownRecord { name: RecordName },
    #[error("could not encode the payload")]
    Encode(#[from] rmp_serde::encode::Error),
    #[error("could not decode the payload")]
    Decode(#[from] rmp_serde::decode::Error),
}
