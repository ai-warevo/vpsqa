pub mod auth;
pub mod shell;

use std::{sync::Arc, time::Instant};

use teloxide::{
    Bot,
    dispatching::{UpdateFilterExt, UpdateHandler},
    dptree,
    types::{Message, Update},
};

use crate::{app::App, commands::Command};

pub type HandlerError = Box<dyn std::error::Error + Send + Sync>;
pub type HandlerResult = Result<(), HandlerError>;

pub fn handler_tree() -> UpdateHandler<HandlerError> {
    dptree::entry().branch(
        Update::filter_message()
            .filter(is_admin_private)
            .filter(|message: Message| message.text().is_some())
            .endpoint(handle_message),
    )
}

fn is_admin_private(message: Message, app: Arc<App>) -> bool {
    let Some(user) = message.from.as_ref() else {
        return false;
    };
    let Ok(user_id) = i64::try_from(user.id.0) else {
        return false;
    };

    message.chat.is_private() && message.chat.id.0 == app.admin_id && user_id == app.admin_id
}

async fn handle_message(bot: Bot, message: Message, app: Arc<App>) -> HandlerResult {
    let Some(text) = message.text() else {
        return Ok(());
    };

    match crate::commands::parse(text) {
        Some(Command::Start) => auth::start(&bot, &message, &app).await,
        Some(Command::Help) => auth::help(&bot, &message, &app).await,
        Some(Command::Lock) => auth::lock(&bot, &message, &app).await,
        Some(Command::Login(password)) => {
            auth::login(&bot, &message, &app, password.as_deref()).await
        }
        None if app.unlocked(Instant::now()) => {
            shell::execute(&bot, &message, &app, text.to_string()).await
        }
        None => auth::password_attempt(&bot, &message, &app, text).await,
    }
}
