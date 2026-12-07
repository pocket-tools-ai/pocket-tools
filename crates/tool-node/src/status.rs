/// How far an operation has come through the processors. `Valid` and
/// `Rejected` are final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Received,
    SchemaOk,
    Valid,
    Rejected,
}

impl Status {
    pub fn is_final(self) -> bool {
        matches!(self, Status::Valid | Status::Rejected)
    }

    pub(crate) fn as_column(self) -> &'static str {
        match self {
            Status::Received => "received",
            Status::SchemaOk => "schema-ok",
            Status::Valid => "valid",
            Status::Rejected => "rejected",
        }
    }

    pub(crate) fn from_column(column: &str) -> Status {
        match column {
            "schema-ok" => Status::SchemaOk,
            "valid" => Status::Valid,
            "rejected" => Status::Rejected,
            _ => Status::Received,
        }
    }
}
