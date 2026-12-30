use dwell_server::{admin, apps, clickhouse::ClickHouse, deletion, identity, intake, migrate, secret::Key, settings, writer};
use sqlx::PgPool;

const HELP: &str = "usage: dwell-server <command>
  migrate                                        create or update the tables
  create-app <name> <web,desktop,android> [zone]  add an app and print its key
  sign-in-key <app id>                           make and print a new key for the tokens that say who signed in
  invite-owner <email>                           print a link for the first owner, or for one who cannot sign in
  reset-second-factor <email>                    take away the second factor of somebody who lost the phone
  create-owner <email>                           add an owner, the password is read from the input
  deletions list                                 print who was deleted, one line of JSON each, without names
  deletions apply                                read these lines from the input and delete again, after a restore
  admin                                          service: the API of the admin app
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
            let mut tx = postgres().await?.begin().await?;
            let (id, key) = apps::create(&mut tx, name, &platforms, zone.first().unwrap_or(&"UTC"), false).await?;
            tx.commit().await?;
            println!("app {id}, key {key}");
        }
        ["sign-in-key", app] => {
            let made = identity::new_key(&postgres().await?, &Key::from_env()?, app.parse()?).await?;
            println!("{}", made.ok_or_else(|| anyhow::anyhow!("there is no app {app}"))?);
        }
        ["invite-owner", email] => println!("{}", admin::invite_owner(&postgres().await?, &admin::public_url(), email).await?),
        ["reset-second-factor", email] => admin::reset_second_factor(&postgres().await?, email).await?,
        ["create-owner", email] => {
            let mut password = String::new();
            std::io::stdin().read_line(&mut password)?;
            admin::create_owner(&postgres().await?, email, password.trim_end_matches(['\r', '\n'])).await?;
        }
        ["deletions", "list"] => for line in deletion::lines(&postgres().await?).await? { println!("{line}") },
        ["deletions", "apply"] => {
            let (pg, ch) = (postgres().await?, ClickHouse::from_env());
            for (n, line) in std::io::stdin().lines().enumerate() {
                let line = line?;
                if !line.trim().is_empty() { deletion::apply(&pg, &ch, &line).await.map_err(|e| e.context(format!("line {}", n + 1)))? }
            }
        }
        ["admin"] => admin::run(PgPool::connect_lazy(&settings::database_url())?).await?,
        // Lazy: the intake starts while PostgreSQL is down.
        ["intake"] => intake::run(PgPool::connect_lazy(&settings::database_url())?).await?,
        ["writer"] => writer::run(PgPool::connect_lazy(&settings::database_url())?, ClickHouse::from_env()).await?,
        _ => anyhow::bail!(HELP),
    }
    Ok(())
}

async fn postgres() -> anyhow::Result<PgPool> { Ok(PgPool::connect(&settings::database_url()).await?) }
