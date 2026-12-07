#![forbid(unsafe_code)]

use std::env::VarError;
use std::process::ExitCode;

use keel::{check_startup, router, AppState};
use zeroize::Zeroize;

fn main() -> ExitCode {
    let (key, secret_from_env) = match load_key() {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("keel: {message}");
            return ExitCode::from(1);
        }
    };
    let secure = match secure_flag() {
        Ok(secure) => secure,
        Err(message) => {
            eprintln!("keel: {message}");
            return ExitCode::from(1);
        }
    };
    let bind = std::env::var("KEEL_BIND").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    if let Err(message) = check_startup(&bind, secret_from_env, secure) {
        eprintln!("keel: {message}");
        return ExitCode::from(1);
    }
    let state = match AppState::new(key, secure) {
        Ok(state) => state,
        Err(message) => {
            eprintln!("keel: {message}");
            return ExitCode::from(1);
        }
    };

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(_) => {
            eprintln!("keel: could not start the runtime");
            return ExitCode::from(1);
        }
    };
    let code = runtime.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(&bind).await {
            Ok(listener) => listener,
            Err(_) => {
                eprintln!("keel: could not bind {bind}");
                return 1;
            }
        };
        eprintln!("keel listening on http://{bind}");
        if axum::serve(listener, router(state)).await.is_err() {
            eprintln!("keel: server stopped");
            return 1;
        }
        0
    });
    ExitCode::from(code)
}

fn load_key() -> Result<(Vec<u8>, bool), &'static str> {
    match std::env::var("KEEL_BAG_SECRET") {
        Err(VarError::NotPresent) => {
            let mut key = vec![0u8; 32];
            if getrandom::getrandom(&mut key).is_err() {
                key.zeroize();
                return Err("could not read from the system random number generator");
            }
            eprintln!(
                "keel: KEEL_BAG_SECRET is unset; using an ephemeral bag key (the bag resets when the process exits)"
            );
            Ok((key, false))
        }
        Err(VarError::NotUnicode(_)) => Err("KEEL_BAG_SECRET is not valid Unicode"),
        Ok(mut value) => {
            if value.len() < 16 {
                value.zeroize();
                return Err("KEEL_BAG_SECRET must be at least 16 bytes");
            }
            if value.len() > 1024 {
                value.zeroize();
                return Err("KEEL_BAG_SECRET must be at most 1024 bytes");
            }
            let key = value.as_bytes().to_vec();
            value.zeroize();
            Ok((key, true))
        }
    }
}

fn secure_flag() -> Result<bool, &'static str> {
    match std::env::var("KEEL_COOKIE_SECURE") {
        Err(VarError::NotPresent) => Ok(false),
        Err(VarError::NotUnicode(_)) => Err("KEEL_COOKIE_SECURE is not valid Unicode"),
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => Ok(true),
        Ok(value) if value == "0" || value.eq_ignore_ascii_case("false") => Ok(false),
        Ok(_) => Err("KEEL_COOKIE_SECURE must be 1, 0, true, or false"),
    }
}
