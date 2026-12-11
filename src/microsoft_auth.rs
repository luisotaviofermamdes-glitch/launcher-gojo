//! Autenticação Microsoft/Xbox/Minecraft através do fluxo oficial Device Code.
//! Define MICROSOFT_CLIENT_ID com o ID de uma aplicação Microsoft registada como
//! cliente público. Não usar credenciais de terceiros nem guardar passwords.
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::{thread, time::Duration};

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBOX_USER_AUTH: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceLogin {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub device_code: String,
    pub interval: u64,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct TokenReply {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XboxReply {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxClaims,
}
#[derive(Debug, Deserialize)]
struct XboxClaims { xui: Vec<Xui> }
#[derive(Debug, Deserialize)]
struct Xui { uhs: String }

#[derive(Debug, Serialize)]
struct XboxProperties<'a> {
    #[serde(rename = "AuthMethod")]
    auth_method: &'a str,
    #[serde(rename = "SiteName")]
    site_name: &'a str,
    #[serde(rename = "RpsTicket")]
    rps_ticket: String,
}
#[derive(Debug, Serialize)]
struct XboxRequest<'a> {
    #[serde(rename = "Properties")]
    properties: XboxProperties<'a>,
    #[serde(rename = "RelyingParty")]
    relying_party: &'a str,
    #[serde(rename = "TokenType")]
    token_type: &'a str,
}
#[derive(Debug, Serialize)]
struct XstsProperties<'a> {
    #[serde(rename = "SandboxId")]
    sandbox_id: &'a str,
    #[serde(rename = "UserTokens")]
    user_tokens: Vec<&'a str>,
}
#[derive(Debug, Serialize)]
struct XstsRequest<'a> {
    #[serde(rename = "Properties")]
    properties: XstsProperties<'a>,
    #[serde(rename = "RelyingParty")]
    relying_party: &'a str,
    #[serde(rename = "TokenType")]
    token_type: &'a str,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MinecraftLogin<'a> {
    identity_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ensure_legacy_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
}

/// Sessão válida em memória. Nunca serializar nem escrever access_token em ficheiros.
#[derive(Debug, Clone)]
pub struct AuthenticatedMinecraft {
    pub profile: MinecraftProfile,
    pub access_token: String,
}
#[derive(Debug, Deserialize)]
struct MinecraftToken { access_token: String }

fn client_id() -> Result<String, String> {
    std::env::var("MICROSOFT_CLIENT_ID")
        .map_err(|_| "Falta MICROSOFT_CLIENT_ID. Configura o ID da aplicação Microsoft antes de iniciar o login.".into())
}

pub fn request_device_code() -> Result<DeviceLogin, String> {
    let client = Client::builder().timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let id = client_id()?;
    let response = client.post(DEVICE_CODE_URL)
        .form(&[("client_id", id.as_str()), ("scope", "XboxLive.signin offline_access")])
        .send().map_err(|e| format!("Falha ao pedir código Microsoft: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Microsoft recusou o pedido de login: {}", response.status()));
    }
    response.json().map_err(|e| format!("Resposta de login inválida: {e}"))
}

pub fn complete_device_login(device: &DeviceLogin) -> Result<AuthenticatedMinecraft, String> {
    let client = Client::builder().timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let id = client_id()?;
    let mut elapsed = 0u64;
    let mut microsoft_token = None;
    while elapsed < device.expires_in {
        thread::sleep(Duration::from_secs(device.interval.max(1)));
        elapsed += device.interval.max(1);
        let response = client.post(TOKEN_URL)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", id.as_str()),
                ("device_code", device.device_code.as_str()),
            ])
            .send().map_err(|e| format!("Erro ao consultar login Microsoft: {e}"))?;
        let reply: TokenReply = response.json().map_err(|e| format!("Resposta Microsoft inválida: {e}"))?;
        if let Some(token) = reply.access_token {
            microsoft_token = Some(token);
            break;
        }
        match reply.error.as_deref() {
            Some("authorization_pending") => continue,
            Some("slow_down") => thread::sleep(Duration::from_secs(5)),
            Some("authorization_declined") => return Err("O login foi recusado pelo utilizador.".into()),
            Some("expired_token") => return Err("O código de login expirou. Pede outro código.".into()),
            Some(other) => return Err(reply.error_description.unwrap_or_else(|| format!("Erro Microsoft: {other}"))),
            None => return Err("A Microsoft não devolveu um token de acesso.".into()),
        }
    }
    let ms_token = microsoft_token.ok_or("O tempo para concluir o login expirou.")?;
    let xbox: XboxReply = client.post(XBOX_USER_AUTH)
        .json(&XboxRequest {
            properties: XboxProperties { auth_method: "RPS", site_name: "user.auth.xboxlive.com", rps_ticket: format!("d={ms_token}") },
            relying_party: "http://auth.xboxlive.com", token_type: "JWT",
        })
        .send().map_err(|e| format!("Falha na autenticação Xbox: {e}"))?
        .error_for_status().map_err(|e| format!("Xbox recusou a autenticação: {e}"))?
        .json().map_err(|e| format!("Resposta Xbox inválida: {e}"))?;
    let xsts: XboxReply = client.post(XSTS_AUTH)
        .json(&XstsRequest {
            properties: XstsProperties { sandbox_id: "RETAIL", user_tokens: vec![xbox.token.as_str()] },
            relying_party: "rp://api.minecraftservices.com/", token_type: "JWT",
        })
        .send().map_err(|e| format!("Falha na validação XSTS: {e}"))?
        .error_for_status().map_err(|e| format!("Xbox XSTS recusou a conta: {e}"))?
        .json().map_err(|e| format!("Resposta XSTS inválida: {e}"))?;
    let uhs = xsts.display_claims.xui.first().ok_or("Xbox não devolveu o identificador da conta.")?.uhs.clone();
    let mc: MinecraftToken = client.post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&MinecraftLogin {
            identity_token: format!("XBL3.0 x={uhs};{}", xsts.token),
            ensure_legacy_enabled: None,
            username: None,
        })
        .send().map_err(|e| format!("Falha no login Minecraft: {e}"))?
        .error_for_status().map_err(|e| format!("Minecraft recusou o login: {e}"))?
        .json().map_err(|e| format!("Resposta Minecraft inválida: {e}"))?;
    let profile = client.get(MC_PROFILE).bearer_auth(&mc.access_token)
        .send().map_err(|e| format!("Falha ao obter perfil Minecraft: {e}"))?
        .error_for_status().map_err(|e| format!("A conta não tem um perfil Java ativo ou não possui o jogo: {e}"))?
        .json().map_err(|e| format!("Perfil Minecraft inválido: {e}"))?;
    Ok(AuthenticatedMinecraft { profile, access_token: mc.access_token })
}
