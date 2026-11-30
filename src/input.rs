use crate::chat_data::Message;

#[derive(Default)]
pub struct ChatInput {
    pub draft: String,
}

impl ChatInput {
    pub fn submit(&mut self, messages: &mut Vec<Message>) -> bool {
        let text = self.draft.trim();
        if text.is_empty() {
            return false;
        }
        messages.push(Message {
            mine: true,
            text: text.to_owned(),
        });
        self.draft.clear();
        true
    }
}
