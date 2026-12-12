/// Whether the processors have judged an operation. `Valid` and `Rejected`
/// are final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Received,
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
            Status::Valid => "valid",
            Status::Rejected => "rejected",
        }
    }

    /// Anything not final is judged again, `schema-ok` that earlier app
    /// versions wrote halfway through included.
    pub(crate) fn from_column(column: &str) -> Status {
        match column {
            "valid" => Status::Valid,
            "rejected" => Status::Rejected,
            _ => Status::Received,
        }
    }
}
