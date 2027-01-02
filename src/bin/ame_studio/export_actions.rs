use super::*;

impl SequenceFileOwnership {
    pub(crate) fn commit(&mut self) {
        self.committed = true;
    }
}
