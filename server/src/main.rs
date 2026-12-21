use dwell_server::{apps, clickhouse::ClickHouse, intake, migrate, settings, writer};
use sqlx::PgPool;

const HELP: &str = "usage: dwell-server <command>
  migrate                                        create or update the tables
  create-app <name> <web,desktop,android> [zone]  add an app and print its key
  intake                                         service: take events from apps
  writer                                         service: move events from the queue to ClickHouse";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["migrate"] => migrate::run(&postgres().await?, &ClickHouse::from_env()).await?,
        ["create-app", name, platforms, ref zone @ ..] if zone.len() < 2 => {
            let platforms: Vec<String> = platforms.split(',').map(Into::into).collect();
            let (id, key) = apps::create(&postgres().await?, name, &platforms, zone.first().unwrap_or(&"UTC")).await?;
            println!("app {id}, key {key}");
        }
        // Lazy: the intake starts while PostgreSQL is down.
        ["intake"] => intake::run(PgPool::connect_lazy(&settings::database_url())?).await?,
        ["writer"] => writer::run(ClickHouse::from_env()).await?,
        _ => anyhow::bail!(HELP),
    }
    Ok(())
}

async fn postgres() -> anyhow::Result<PgPool> { Ok(PgPool::connect(&settings::database_url()).await?) }
