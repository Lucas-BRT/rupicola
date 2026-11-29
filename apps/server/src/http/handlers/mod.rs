//! One file per resource; each handler extracts the request, calls its use case and
//! shapes the response.

/// Generates a standard Axum handler delegating `(State, Principal, Path..., Json?)` to a
/// service function.
///
/// Forms:
/// - `name(p1, p2) -> Ret => svc`: returns `Result<Json<Ret>, ApiError>` (0..3 path params)
/// - `name(p1; body: BodyTy) -> Ret => [move] svc`: extracts `Json<body>`; add `move` when `svc`
///   takes `BodyTy` by value instead of `&BodyTy`
/// - `created ...`: returns `(StatusCode::CREATED, Json<Ret>)`
/// - `no_content ... => svc`: returns `StatusCode::NO_CONTENT`
/// - `p1: Type`: parses that path segment into `Type`; a segment that does not parse is not found
/// - `anon created ...`: omits `Principal` (for unauthenticated endpoints like `sign_in`)
macro_rules! handler {
    // GET/POST/etc. returning Json<Ret> (no body)
    ($(#[$meta:meta])* $name:ident() -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $svc(&state, &principal).await.map(axum::Json)
        }
    };
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1).await.map(axum::Json)
        }
    };
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?, $p2:ident $(: $t2:ty)?) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path(($p1, $p2)): axum::extract::Path<(String, String)>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $(let $p2: $t2 = crate::http::extract::segment(&$p2)?;)?
            $svc(&state, &principal, &$p1, &$p2).await.map(axum::Json)
        }
    };

    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?, $p2:ident $(: $t2:ty)?, $p3:ident $(: $t3:ty)?) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path(($p1, $p2, $p3)): axum::extract::Path<(String, String, String)>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $(let $p2: $t2 = crate::http::extract::segment(&$p2)?;)?
            $(let $p3: $t3 = crate::http::extract::segment(&$p3)?;)?
            $svc(&state, &principal, &$p1, &$p2, &$p3).await.map(axum::Json)
        }
    };

    // With Json body (by value: `move`) -> Json<Ret>
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?; $b:ident : $bt:ty) -> $ret:ty => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1, $b).await.map(axum::Json)
        }
    };
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?, $p2:ident $(: $t2:ty)?; $b:ident : $bt:ty) -> $ret:ty => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path(($p1, $p2)): axum::extract::Path<(String, String)>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $(let $p2: $t2 = crate::http::extract::segment(&$p2)?;)?
            $svc(&state, &principal, &$p1, &$p2, $b).await.map(axum::Json)
        }
    };

    // With Json body (by ref) -> Json<Ret>
    ($(#[$meta:meta])* $name:ident(; $b:ident : $bt:ty) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $svc(&state, &principal, &$b).await.map(axum::Json)
        }
    };
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?; $b:ident : $bt:ty) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1, &$b).await.map(axum::Json)
        }
    };
    ($(#[$meta:meta])* $name:ident($p1:ident $(: $t1:ty)?, $p2:ident $(: $t2:ty)?; $b:ident : $bt:ty) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path(($p1, $p2)): axum::extract::Path<(String, String)>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::Json<$ret>, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $(let $p2: $t2 = crate::http::extract::segment(&$p2)?;)?
            $svc(&state, &principal, &$p1, &$p2, &$b).await.map(axum::Json)
        }
    };

    // Returning (StatusCode::CREATED, Json<Ret>)
    ($(#[$meta:meta])* created $name:ident($p1:ident $(: $t1:ty)?) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
        ) -> Result<(axum::http::StatusCode, axum::Json<$ret>), crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1)
                .await
                .map(|v| (axum::http::StatusCode::CREATED, axum::Json(v)))
        }
    };
    ($(#[$meta:meta])* created $name:ident(; $b:ident : $bt:ty) -> $ret:ty => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<(axum::http::StatusCode, axum::Json<$ret>), crate::domain::ApiError> {
            $svc(&state, &principal, $b)
                .await
                .map(|v| (axum::http::StatusCode::CREATED, axum::Json(v)))
        }
    };
    ($(#[$meta:meta])* created $name:ident($p1:ident $(: $t1:ty)?; $b:ident : $bt:ty) -> $ret:ty => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<(axum::http::StatusCode, axum::Json<$ret>), crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1, $b)
                .await
                .map(|v| (axum::http::StatusCode::CREATED, axum::Json(v)))
        }
    };
    ($(#[$meta:meta])* created $name:ident($p1:ident $(: $t1:ty)?; $b:ident : $bt:ty) -> $ret:ty => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<(axum::http::StatusCode, axum::Json<$ret>), crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1, &$b)
                .await
                .map(|v| (axum::http::StatusCode::CREATED, axum::Json(v)))
        }
    };

    // Returning StatusCode::NO_CONTENT
    ($(#[$meta:meta])* no_content $name:ident() => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
        ) -> Result<axum::http::StatusCode, crate::domain::ApiError> {
            $svc(&state, &principal).await?;
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    };
    ($(#[$meta:meta])* no_content $name:ident(; $b:ident : $bt:ty) => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::http::StatusCode, crate::domain::ApiError> {
            $svc(&state, &principal, $b).await?;
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    };
    ($(#[$meta:meta])* no_content $name:ident($p1:ident $(: $t1:ty)?; $b:ident : $bt:ty) => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<axum::http::StatusCode, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1, &$b).await?;
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    };
    ($(#[$meta:meta])* no_content $name:ident($p1:ident $(: $t1:ty)?) => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path($p1): axum::extract::Path<String>,
        ) -> Result<axum::http::StatusCode, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $svc(&state, &principal, &$p1).await?;
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    };
    ($(#[$meta:meta])* no_content $name:ident($p1:ident $(: $t1:ty)?, $p2:ident $(: $t2:ty)?) => $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            principal: crate::domain::Principal,
            axum::extract::Path(($p1, $p2)): axum::extract::Path<(String, String)>,
        ) -> Result<axum::http::StatusCode, crate::domain::ApiError> {
            $(let $p1: $t1 = crate::http::extract::segment(&$p1)?;)?
            $(let $p2: $t2 = crate::http::extract::segment(&$p2)?;)?
            $svc(&state, &principal, &$p1, &$p2).await?;
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    };

    // Anonymous (no Principal) returning (StatusCode::CREATED, Json<Ret>)
    ($(#[$meta:meta])* anon created $name:ident(; $b:ident : $bt:ty) -> $ret:ty => move $svc:path) => {
        $(#[$meta])*
        pub async fn $name(
            axum::extract::State(state): axum::extract::State<crate::state::Shared>,
            crate::http::extract::ApiJson($b): crate::http::extract::ApiJson<$bt>,
        ) -> Result<(axum::http::StatusCode, axum::Json<$ret>), crate::domain::ApiError> {
            $svc(&state, $b)
                .await
                .map(|v| (axum::http::StatusCode::CREATED, axum::Json(v)))
        }
    };
}

pub mod account;
pub mod captures;
pub mod credentials;
pub mod design;
pub mod design_systems;
pub mod fixes;
pub mod jobs;
pub mod limits;
pub mod lineage;
pub mod problems;
pub mod projects;
pub mod publish;
pub mod removal;
pub mod scenarios;
pub mod search;
pub mod selections;
pub mod settings;
pub mod topics;
