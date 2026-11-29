//! `HttpApi` against a stub server: paths, bearer tokens and how statuses become errors.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{delete, get, post, put},
};
use rupicola_api::{
    AuditEvent, Capture, CaptureStatus, CaptureSummary, Credential, Credentials, Environment,
    ErrorBody, Finding, Inspection, Invite, IssuedCredential, IssuedInvite, Limits, Me, Member,
    Missing, MissingQuery, NewCredential, NewFinding, NewInvite, NewProject, PasswordChange,
    Project, Redeem, Role, SessionToken, SetupStatus, TokenKind,
};
use rupicola_client::{Api, ClientError, HttpApi, McpReply};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const TOKEN: &str = "stub-token";
const HANDLE: &str = "ada";
const PASSWORD: &str = "correct horse battery";
const RETRY_AFTER_SECS: u64 = 7;
const PROJECT: &str = "demo";
const LABEL: &str = "Demo project";
const CONFLICT_MESSAGE: &str = "a project with this id already exists";
const KNOWN_BLOB: &[u8] = b"already stored";
const NEW_BLOB: &[u8] = b"not stored yet";
const SCENARIO: &str = "Fixture";
const CAPTURE_ID: &str = "capture-1";
const MCP_PAYLOAD: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
const MCP_BODY: &str = "pong";

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn error(status: StatusCode, code: &str, message: &str) -> (StatusCode, Json<ErrorBody>) {
    (
        status,
        Json(ErrorBody {
            code: code.to_owned(),
            message: message.to_owned(),
        }),
    )
}

fn credential() -> Credential {
    Credential {
        id: id_of(TOKEN_ID),
        kind: TokenKind::Machine,
        label: TOKEN_LABEL.to_owned(),
        project_id: None,
        created_at: rupicola_api::TimestampMs::new(0),
        expires_at: None,
        last_used_at: None,
    }
}

fn project() -> Project {
    Project {
        id: rupicola_api::ProjectId::parse(PROJECT).unwrap(),
        label: LABEL.to_owned(),
        created_at: rupicola_api::TimestampMs::new(0),
        role: Some(Role::Owner),
    }
}

fn new_project() -> NewProject {
    NewProject {
        id: rupicola_api::ProjectId::parse(PROJECT).unwrap(),
        label: LABEL.to_owned(),
    }
}

fn credentials(password: &str) -> Credentials {
    Credentials {
        handle: rupicola_api::Handle::from(HANDLE),
        password: password.to_owned(),
    }
}

fn sha256(data: &[u8]) -> rupicola_api::Sha256Hex {
    rupicola_api::Sha256Hex::of(data)
}

const INVITE_CODE: &str = "invite-code";
const MACHINE_TOKEN: &str = "machine-secret";
const TOKEN_LABEL: &str = "laptop";
const TOKEN_ID: &str = "digest-1";

/// The id of the fixture credential named `name`.
fn id_of(name: &str) -> rupicola_api::CredentialId {
    rupicola_api::TokenDigest::of(name).credential_id()
}
const AUDIT_EVENT: &str = "member-added";
const WRONG_PASSWORD_MESSAGE: &str = "the current password is incorrect";

const ARTIFACT_BYTES: &[u8] = b"0123456789";
const ARTIFACT_TYPE: &str = "image/png";
const FINDING_NOTE: &str = "Focus is visible.";

/// Stub of the capture reading, finding and artifact routes.
fn capture_routes() -> Router {
    Router::new()
        .route(
            "/v1/projects/{id}/captures",
            get(|Path(id): Path<String>| async move {
                Json(vec![CaptureSummary {
                    id: rupicola_api::CaptureId::parse(id).unwrap(),
                    scenario: SCENARIO.to_owned(),
                    status: CaptureStatus::Complete,
                    inspection: Inspection::Pending,
                    created_at: rupicola_api::TimestampMs::new(0),
                    preview: None,
                }])
            }),
        )
        .route(
            "/v1/captures/{id}",
            get(|Path(id): Path<String>| async move {
                if id == CAPTURE_ID {
                    Ok(Json(capture(&id)))
                } else {
                    Err(error(StatusCode::NOT_FOUND, "not-found", "not found"))
                }
            }),
        )
        .route(
            "/v1/captures/{id}/findings",
            post(|Json(form): Json<NewFinding>| async move {
                Json(Finding {
                    id: rupicola_api::FindingId::parse("f1").unwrap(),
                    note: form.note,
                    evidence_artifact_id: form.evidence_artifact_id,
                    author: Some(rupicola_api::Handle::from(HANDLE)),
                    created_at: rupicola_api::TimestampMs::new(0),
                })
            }),
        )
        .route(
            "/v1/artifacts/{id}",
            get(|headers: HeaderMap| async move {
                let mut reply = HeaderMap::new();
                reply.insert(header::CONTENT_TYPE, ARTIFACT_TYPE.parse().unwrap());
                if headers.contains_key(header::RANGE) {
                    reply.insert(header::CONTENT_RANGE, "bytes 2-4/10".parse().unwrap());
                    (
                        StatusCode::PARTIAL_CONTENT,
                        reply,
                        ARTIFACT_BYTES[2..5].to_vec(),
                    )
                } else {
                    (StatusCode::OK, reply, ARTIFACT_BYTES.to_vec())
                }
            }),
        )
}

fn capture(id: &str) -> Capture {
    Capture {
        id: rupicola_api::CaptureId::parse(id).unwrap(),
        project_id: rupicola_api::ProjectId::parse(PROJECT).unwrap(),
        scenario: SCENARIO.to_owned(),
        revision: None,
        status: CaptureStatus::Complete,
        blocker: None,
        inspection: Inspection::Pending,
        environment: Environment::default(),
        created_at: rupicola_api::TimestampMs::new(0),
        checkpoints: vec![],
        clips: vec![],
        findings: vec![],
        deleted: None,
        plan_spec: None,
        plan_digest: None,
    }
}

/// Stub of the member, audit and invitation routes; each answers with what it was asked
/// for, so a test can tell the path reached it.
fn access_routes() -> Router {
    Router::new()
        .route(
            "/v1/projects/{id}/members",
            get(|Path(id): Path<String>| async move {
                Json(vec![Member {
                    handle: rupicola_api::Handle::from(id),
                    role: Role::Reader,
                }])
            }),
        )
        .route(
            "/v1/projects/{id}/members/{handle}",
            delete(|Path((_, handle)): Path<(String, String)>| async move {
                if handle == HANDLE {
                    StatusCode::NO_CONTENT
                } else {
                    StatusCode::NOT_FOUND
                }
            }),
        )
        .route(
            "/v1/projects/{id}/audit",
            get(|Path(id): Path<String>| async move {
                Json(vec![AuditEvent {
                    id: rupicola_api::AuditEventId::parse("1").unwrap(),
                    actor: rupicola_api::Handle::from(id),
                    event: AUDIT_EVENT.to_owned(),
                    occurred_at: rupicola_api::TimestampMs::new(0),
                }])
            }),
        )
        .route(
            "/v1/projects/{id}/invites",
            post(|Json(form): Json<NewInvite>| async move {
                Json(IssuedInvite {
                    code: rupicola_api::InviteCode::from(INVITE_CODE),
                    invite: Invite {
                        id: id_of("digest"),
                        role: form.role,
                        created_by: None,
                        expires_at: rupicola_api::TimestampMs::new(0),
                    },
                })
            }),
        )
        .route(
            "/v1/me/password",
            put(|Json(form): Json<PasswordChange>| async move {
                if form.current == PASSWORD {
                    Ok(StatusCode::NO_CONTENT)
                } else {
                    Err(error(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "invalid",
                        WRONG_PASSWORD_MESSAGE,
                    ))
                }
            }),
        )
        .route(
            "/v1/sessions/others",
            delete(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/v1/tokens",
            get(|| async { Json(vec![credential()]) }).post(
                |Json(form): Json<NewCredential>| async move {
                    Json(IssuedCredential {
                        token: rupicola_api::SecretToken::from(MACHINE_TOKEN),
                        credential: Credential {
                            label: form.label,
                            ..credential()
                        },
                    })
                },
            ),
        )
        .route(
            "/v1/tokens/{id}",
            delete(|Path(id): Path<String>| async move {
                if id == id_of(TOKEN_ID).as_str() {
                    StatusCode::NO_CONTENT
                } else {
                    StatusCode::NOT_FOUND
                }
            }),
        )
        .route(
            "/v1/invites/redeem",
            post(|Json(form): Json<Redeem>| async move {
                if form.code == INVITE_CODE {
                    Ok(Json(project()))
                } else {
                    Err(error(StatusCode::FORBIDDEN, "forbidden", "unknown code"))
                }
            }),
        )
}

/// Stub of the blob, capture and MCP routes; counts the uploads it receives.
fn upload_routes(uploads: Arc<AtomicUsize>) -> Router {
    Router::new()
        .route(
            "/v1/projects/{id}/blobs/missing",
            post(|Json(query): Json<MissingQuery>| async move {
                let missing = query
                    .sha256
                    .into_iter()
                    .filter(|sha| sha != &self::sha256(KNOWN_BLOB))
                    .collect();
                Json(Missing {
                    missing,
                    limits: Limits {
                        max_blob_bytes: 1024,
                        max_image_bytes: 1024,
                        max_video_bytes: 1024,
                        max_artifacts_per_capture: 16,
                        max_body_bytes: 1024,
                        max_missing_batch: 16,
                        upload_timeout_secs: 60,
                        upload_idle_secs: 10,
                    },
                })
            }),
        )
        .route(
            "/v1/projects/{id}/blobs/{sha256}",
            put(|State(uploads): State<Arc<AtomicUsize>>| async move {
                uploads.fetch_add(1, Ordering::SeqCst);
                StatusCode::CREATED
            }),
        )
        .route(
            "/mcp",
            post(|| async { (StatusCode::BAD_GATEWAY, MCP_BODY) }),
        )
        .with_state(uploads)
}

async fn serve() -> (HttpApi, Arc<AtomicUsize>) {
    let uploads = Arc::new(AtomicUsize::new(0));
    let app = upload_routes(Arc::clone(&uploads))
        .merge(access_routes())
        .merge(capture_routes())
        .route(
            "/v1/sessions",
            post(|Json(form): Json<Credentials>| async move {
                if form.password == PASSWORD {
                    Ok(Json(SessionToken {
                        token: rupicola_api::SecretToken::from(TOKEN),
                        expires_at: rupicola_api::TimestampMs::new(0),
                    }))
                } else {
                    Err((
                        StatusCode::TOO_MANY_REQUESTS,
                        [(header::RETRY_AFTER, RETRY_AFTER_SECS.to_string())],
                    ))
                }
            }),
        )
        .route(
            "/v1/setup",
            get(|| async { Json(SetupStatus { required: true }) }),
        )
        .route(
            "/v1/me",
            get(|headers: HeaderMap| async move {
                if bearer(&headers) == Some(TOKEN) {
                    Ok(Json(Me {
                        kind: TokenKind::Session,
                        handle: Some(rupicola_api::Handle::from(HANDLE)),
                        admin: false,
                        project: None,
                    }))
                } else {
                    Err(error(StatusCode::UNAUTHORIZED, "unauthorized", "sign in"))
                }
            }),
        )
        .route(
            "/v1/projects",
            get(|| async { Json(vec![project()]) }).post(|Json(_): Json<NewProject>| async {
                error(StatusCode::CONFLICT, "conflict", CONFLICT_MESSAGE)
            }),
        )
        .route(
            "/v1/sessions/current",
            delete(|| async { StatusCode::NO_CONTENT }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (
        HttpApi::new(&format!("http://{address}/")).unwrap(),
        uploads,
    )
}

#[tokio::test]
async fn calls_reach_their_routes_with_the_bearer_token() {
    let (api, _) = serve().await;
    let session = api.sign_in(&credentials(PASSWORD)).await.unwrap();
    assert_eq!(session.token, TOKEN);
    assert_eq!(
        api.me(TOKEN).await.unwrap().handle,
        Some(rupicola_api::Handle::from(HANDLE))
    );
    assert_eq!(api.projects(TOKEN).await.unwrap(), vec![project()]);
    assert!(api.setup_required().await.unwrap());
    api.sign_out(TOKEN).await.unwrap();
}

#[tokio::test]
async fn statuses_become_typed_errors() {
    let (api, _) = serve().await;
    assert_eq!(api.me("wrong").await.err(), Some(ClientError::Unauthorized));
    assert_eq!(
        api.sign_in(&credentials("")).await.err(),
        Some(ClientError::RateLimited {
            retry_after: Some(RETRY_AFTER_SECS)
        })
    );
    assert_eq!(
        api.create_project(TOKEN, &new_project()).await.err(),
        Some(ClientError::Conflict(CONFLICT_MESSAGE.to_owned()))
    );
}

#[tokio::test]
async fn an_unreachable_backend_is_reported_as_unavailable() {
    let api = HttpApi::new("http://127.0.0.1:1").unwrap();
    assert!(matches!(
        api.me(TOKEN).await,
        Err(ClientError::Unavailable(_))
    ));
}

#[tokio::test]
async fn a_blob_the_backend_has_is_not_uploaded_again() {
    let (api, uploads) = serve().await;
    let missing = api
        .missing_blobs(
            TOKEN,
            &rupicola_api::ProjectId::parse(PROJECT).unwrap(),
            &MissingQuery {
                sha256: vec![sha256(KNOWN_BLOB), sha256(NEW_BLOB)],
            },
        )
        .await
        .unwrap();
    assert_eq!(missing.missing, vec![sha256(NEW_BLOB)]);
    assert_eq!(uploads.load(Ordering::SeqCst), 0);
    api.upload_project_blob(
        TOKEN,
        &rupicola_api::ProjectId::parse(PROJECT).unwrap(),
        &sha256(NEW_BLOB),
        NEW_BLOB.to_vec(),
    )
    .await
    .unwrap();
    assert_eq!(uploads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_mcp_answer_is_relayed_whatever_its_status() {
    let (api, _) = serve().await;
    assert_eq!(
        api.mcp(TOKEN, MCP_PAYLOAD).await.unwrap(),
        McpReply {
            status: StatusCode::BAD_GATEWAY.as_u16(),
            body: MCP_BODY.to_owned()
        }
    );
}

#[tokio::test]
async fn project_access_is_read_and_changed_through_its_routes() {
    let (api, _) = serve().await;
    let members = api
        .members(TOKEN, &rupicola_api::ProjectId::parse(PROJECT).unwrap())
        .await
        .unwrap();
    assert_eq!(members[0].handle, PROJECT);
    assert_eq!(
        api.audit(TOKEN, &rupicola_api::ProjectId::parse(PROJECT).unwrap())
            .await
            .unwrap()[0]
            .event,
        AUDIT_EVENT
    );
    api.remove_member(
        TOKEN,
        &rupicola_api::ProjectId::parse(PROJECT).unwrap(),
        HANDLE,
    )
    .await
    .unwrap();
    assert_eq!(
        api.remove_member(
            TOKEN,
            &rupicola_api::ProjectId::parse(PROJECT).unwrap(),
            "nobody"
        )
        .await
        .err(),
        Some(ClientError::NotFound)
    );
}

#[tokio::test]
async fn machine_tokens_are_issued_listed_and_revoked() {
    let (api, _) = serve().await;
    let issued = api
        .create_token(
            TOKEN,
            &NewCredential {
                label: "ci".to_owned(),
            },
        )
        .await
        .unwrap();
    assert_eq!(issued.token, MACHINE_TOKEN);
    assert_eq!(issued.credential.label, "ci");
    assert_eq!(api.tokens(TOKEN).await.unwrap(), vec![credential()]);
    api.delete_token(TOKEN, &id_of(TOKEN_ID)).await.unwrap();
    assert_eq!(
        api.delete_token(TOKEN, &id_of("missing")).await.err(),
        Some(ClientError::NotFound)
    );
}

#[tokio::test]
async fn an_invitation_is_issued_and_redeemed() {
    let (api, _) = serve().await;
    let issued = api
        .create_invite(
            TOKEN,
            &rupicola_api::ProjectId::parse(PROJECT).unwrap(),
            &NewInvite {
                role: Role::Reviewer,
                hours: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(issued.code, INVITE_CODE);
    assert_eq!(issued.invite.role, Role::Reviewer);
    let joined = api
        .redeem_invite(
            TOKEN,
            &Redeem {
                code: issued.code.clone(),
            },
        )
        .await
        .unwrap();
    assert_eq!(joined, project());
    assert_eq!(
        api.redeem_invite(
            TOKEN,
            &Redeem {
                code: rupicola_api::InviteCode::from("wrong")
            }
        )
        .await
        .err(),
        Some(ClientError::Forbidden)
    );
}

#[tokio::test]
async fn the_password_is_changed_and_other_sessions_can_be_ended() {
    let (api, _) = serve().await;
    let change = |current: &str| PasswordChange {
        current: current.to_owned(),
        new: "another long password".to_owned(),
    };
    api.change_password(TOKEN, &change(PASSWORD)).await.unwrap();
    assert_eq!(
        api.change_password(TOKEN, &change("wrong")).await.err(),
        Some(ClientError::Invalid(WRONG_PASSWORD_MESSAGE.to_owned()))
    );
    api.sign_out_others(TOKEN).await.unwrap();
}

#[tokio::test]
async fn captures_are_listed_read_and_annotated() {
    let (api, _) = serve().await;
    let listed = api
        .captures(TOKEN, &rupicola_api::ProjectId::parse(PROJECT).unwrap())
        .await
        .unwrap();
    assert_eq!(listed[0].scenario, SCENARIO);
    assert_eq!(api.capture(TOKEN, CAPTURE_ID).await.unwrap().id, CAPTURE_ID);
    assert_eq!(
        api.capture(TOKEN, "missing").await.err(),
        Some(ClientError::NotFound)
    );
    let finding = api
        .add_finding(
            TOKEN,
            CAPTURE_ID,
            &NewFinding {
                note: FINDING_NOTE.to_owned(),
                evidence_artifact_id: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(finding.note, FINDING_NOTE);
}

#[tokio::test]
async fn an_artifact_comes_whole_or_as_the_part_asked_for() {
    let (api, _) = serve().await;
    let whole = api.artifact(TOKEN, "a1", None).await.unwrap();
    assert_eq!(whole.status, StatusCode::OK.as_u16());
    assert_eq!(whole.bytes, ARTIFACT_BYTES);
    assert_eq!(whole.content_type.as_deref(), Some(ARTIFACT_TYPE));
    let part = api
        .artifact(TOKEN, "a1", Some("bytes=2-4".to_owned()))
        .await
        .unwrap();
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT.as_u16());
    assert_eq!(part.bytes, &ARTIFACT_BYTES[2..5]);
    assert_eq!(part.content_range.as_deref(), Some("bytes 2-4/10"));
}
