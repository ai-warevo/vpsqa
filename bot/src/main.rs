use std::{path::Path, sync::Arc, time::Duration};

use aw_devops_bot::{
    app::{App, SESSION_TTL},
    config::Config,
    handlers,
    shell::ShellConfig,
};
use teloxide::{
    Bot, dispatching::Dispatcher, dptree::deps, error_handlers::IgnoringErrorHandler,
    update_listeners::Polling,
};

const CONFIG_PATH: &str = "/etc/aw-devops-bot/config.json";

#[tokio::main]
async fn main() {
    let config = match Config::load_from(Path::new(CONFIG_PATH)) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("aw-devops-bot: {error}");
            std::process::exit(1);
        }
    };

    let bot = Bot::new(config.bot_token);
    let app = Arc::new(App::new(
        config.admin_id,
        config.password,
        SESSION_TTL,
        ShellConfig::default(),
    ));

    let listener = Polling::builder(bot.clone())
        .timeout(Duration::from_secs(30))
        .drop_pending_updates()
        .delete_webhook()
        .await
        .build();

    let mut dispatcher = Dispatcher::builder(bot, handlers::handler_tree())
        .dependencies(deps![app])
        .distribution_function(|_| None::<()>)
        .default_handler(|_update| async {})
        .error_handler(IgnoringErrorHandler::new())
        .enable_ctrlc_handler()
        .build();

    eprintln!("aw-devops-bot: started");
    match dispatcher
        .try_dispatch_with_listener(listener, IgnoringErrorHandler::new())
        .await
    {
        Ok(()) => eprintln!("aw-devops-bot: stopped"),
        Err(_) => {
            eprintln!("aw-devops-bot: stopped after a Telegram error");
            std::process::exit(1);
        }
    }
}
