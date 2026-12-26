//! Secrets with a recognisable shape: a fixed prefix, or a format nothing else uses.

use super::Confidence::{self, Likely, Sure};

pub struct Shape {
    pub id: &'static str,
    pub name: &'static str,
    /// Text that has to be there before the pattern is tried. Lowercase, matched without case.
    pub keywords: &'static [&'static str],
    /// The first group is the secret, or the whole match when there's no group.
    pub pattern: &'static str,
    pub confidence: Confidence,
    /// How many of its first characters are public and safe to show.
    pub prefix: usize,
    /// Where the person can revoke it.
    pub revoke: &'static str,
}

const fn s(
    id: &'static str,
    name: &'static str,
    keywords: &'static [&'static str],
    pattern: &'static str,
    confidence: Confidence,
    prefix: usize,
    revoke: &'static str,
) -> Shape {
    Shape { id, name, keywords, pattern, confidence, prefix, revoke }
}

#[rustfmt::skip]
pub const SHAPES: &[Shape] = &[
    // AI providers
    s("anthropic", "Anthropic key", &["sk-ant-"], r"sk-ant-[a-z0-9]{3,8}-[A-Za-z0-9_-]{24,}", Sure, 7, "https://console.anthropic.com/settings/keys"),
    s("openrouter", "OpenRouter key", &["sk-or-"], r"sk-or-v1-[0-9a-f]{40,}", Sure, 6, "https://openrouter.ai/settings/keys"),
    s("openai", "OpenAI key", &["sk-proj-", "sk-svcacct-", "sk-admin-", "t3blbkfj"], r"sk-(?:(?:proj|svcacct|admin)-[A-Za-z0-9_-]{24,}|[A-Za-z0-9]{18,}T3BlbkFJ[A-Za-z0-9]{18,})", Sure, 3, "https://platform.openai.com/api-keys"),
    s("sk-key", "sk- API key", &["sk-"], r"sk-[A-Za-z0-9]{24,}", Likely, 3, ""),
    s("huggingface", "Hugging Face token", &["hf_"], r"hf_[A-Za-z0-9]{30,}", Sure, 3, "https://huggingface.co/settings/tokens"),
    s("groq", "Groq key", &["gsk_"], r"gsk_[A-Za-z0-9]{40,}", Sure, 4, "https://console.groq.com/keys"),
    s("xai", "xAI key", &["xai-"], r"xai-[A-Za-z0-9]{40,}", Sure, 4, "https://console.x.ai"),
    s("perplexity", "Perplexity key", &["pplx-"], r"pplx-[A-Za-z0-9]{40,}", Sure, 5, "https://www.perplexity.ai/settings/api"),
    s("replicate", "Replicate token", &["r8_"], r"r8_[A-Za-z0-9]{36,}", Sure, 3, "https://replicate.com/account/api-tokens"),
    s("nvidia", "NVIDIA key", &["nvapi-"], r"nvapi-[A-Za-z0-9_-]{40,}", Sure, 6, "https://build.nvidia.com/settings/api-keys"),
    s("cerebras", "Cerebras key", &["csk-"], r"csk-[a-z0-9]{40,}", Sure, 4, "https://cloud.cerebras.ai"),
    // Code hosts and package registries
    s("github", "GitHub token", &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"], r"gh[pousr]_[A-Za-z0-9]{36,}", Sure, 4, "https://github.com/settings/tokens"),
    s("github-fine", "GitHub fine-grained token", &["github_pat_"], r"github_pat_[A-Za-z0-9_]{50,}", Sure, 11, "https://github.com/settings/personal-access-tokens"),
    s("gitlab", "GitLab token", &["glpat-", "gldt-", "glrt-", "glcbt-", "glptt-", "glsoat-"], r"gl(?:pat|dt|rt|cbt|ptt|soat)-[A-Za-z0-9_.-]{20,}", Sure, 6, "https://gitlab.com/-/user_settings/personal_access_tokens"),
    s("npm", "npm token", &["npm_"], r"npm_[A-Za-z0-9]{36,}", Sure, 4, "https://www.npmjs.com/settings/~/tokens"),
    s("pypi", "PyPI token", &["pypi-ageichlwas"], r"pypi-AgEIcHlwaS[A-Za-z0-9_-]{40,}", Sure, 5, "https://pypi.org/manage/account/token/"),
    s("crates", "crates.io token", &["cio"], r"cio[A-Za-z0-9]{32}", Likely, 3, "https://crates.io/settings/tokens"),
    s("rubygems", "RubyGems key", &["rubygems_"], r"rubygems_[0-9a-f]{48}", Sure, 9, "https://rubygems.org/profile/api_keys"),
    s("docker", "Docker token", &["dckr_pat_", "dckr_oat_"], r"dckr_[po]at_[A-Za-z0-9_-]{24,}", Sure, 9, "https://app.docker.com/settings/personal-access-tokens"),
    // Clouds and hosting
    s("aws-id", "AWS access key ID", &["akia", "asia", "abia", "acca"], r"(?:AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16}", Sure, 4, "https://console.aws.amazon.com/iam/home#/security_credentials"),
    s("google", "Google API key", &["aiza"], r"AIza[0-9A-Za-z_-]{35}", Sure, 4, "https://console.cloud.google.com/apis/credentials"),
    s("google-secret", "Google OAuth secret", &["gocspx-"], r"GOCSPX-[A-Za-z0-9_-]{28}", Sure, 7, "https://console.cloud.google.com/apis/credentials"),
    s("google-token", "Google access token", &["ya29."], r"ya29\.[A-Za-z0-9_-]{30,}", Sure, 5, "https://myaccount.google.com/connections"),
    s("google-refresh", "Google refresh token", &["1//0"], r"1//0[A-Za-z0-9_-]{36,}", Sure, 4, "https://myaccount.google.com/connections"),
    s("digitalocean", "DigitalOcean token", &["dop_v1_", "doo_v1_", "dor_v1_"], r"do[opr]_v1_[0-9a-f]{64}", Sure, 7, "https://cloud.digitalocean.com/account/api/tokens"),
    s("cloudflare", "Cloudflare token", &["cfut_", "cfat_", "cfk_"], r"cf(?:ut|at|k)_[A-Za-z0-9_-]{36,}", Sure, 5, "https://dash.cloudflare.com/profile/api-tokens"),
    s("tailscale", "Tailscale key", &["tskey-"], r"tskey-[a-z]+-[A-Za-z0-9_-]{16,}", Sure, 6, "https://login.tailscale.com/admin/settings/keys"),
    s("vercel", "Vercel token", &["vcp_", "vci_", "vca_", "vcr_", "vck_"], r"vc[piark]_[A-Za-z0-9]{24,}", Sure, 4, "https://vercel.com/account/settings/tokens"),
    s("netlify", "Netlify token", &["nfp_"], r"nfp_[A-Za-z0-9]{36,}", Sure, 4, "https://app.netlify.com/user/applications"),
    s("fly", "Fly.io token", &["fm2_", "fo1_"], r"(?:fm2|fo1)_[A-Za-z0-9+/=_-]{40,}", Sure, 4, "https://fly.io/user/personal_access_tokens"),
    s("supabase", "Supabase key", &["sbp_", "sb_secret_"], r"(?:sbp_[0-9a-f]{40}|sb_secret_[A-Za-z0-9_-]{20,})", Sure, 4, "https://supabase.com/dashboard/account/tokens"),
    s("neon", "Neon key", &["napi_"], r"napi_[a-z0-9]{40,}", Sure, 5, "https://console.neon.tech/app/settings/api-keys"),
    s("planetscale", "PlanetScale secret", &["pscale_"], r"pscale_(?:tkn|pw|oauth)_[A-Za-z0-9_.-]{30,}", Sure, 7, "https://app.planetscale.com"),
    s("databricks", "Databricks token", &["dapi"], r"dapi[0-9a-f]{32}(?:-\d)?", Sure, 4, "https://accounts.cloud.databricks.com"),
    s("vault", "HashiCorp Vault token", &["hvs.", "hvb."], r"hv[sb]\.[A-Za-z0-9_-]{24,}", Sure, 4, "https://developer.hashicorp.com/vault/docs/commands/token/revoke"),
    s("doppler", "Doppler token", &["dp.pt.", "dp.st.", "dp.sa.", "dp.ct."], r"dp\.(?:pt|st|sa|ct)\.[A-Za-z0-9._-]{36,}", Sure, 6, "https://dashboard.doppler.com"),
    // Chat, mail and phone
    s("slack", "Slack token", &["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-", "xoxe-", "xapp-"], r"(?:xox[abprse]|xapp)-[A-Za-z0-9-]{20,}", Sure, 5, "https://api.slack.com/apps"),
    s("slack-hook", "Slack webhook", &["hooks.slack.com/services/"], r"hooks\.slack\.com/services/(T[A-Z0-9]+/B[A-Z0-9]+/[A-Za-z0-9]{20,})", Sure, 0, "https://api.slack.com/apps"),
    s("discord-hook", "Discord webhook", &["/api/webhooks/"], r"discord(?:app)?\.com/api/webhooks/(\d{17,20}/[A-Za-z0-9_-]{60,})", Sure, 0, "https://discord.com/developers/applications"),
    s("telegram", "Telegram bot token", &[":aa"], r"\d{8,10}:AA[A-Za-z0-9_-]{33}", Sure, 0, "https://t.me/BotFather"),
    s("sendgrid", "SendGrid key", &["sg."], r"SG\.[A-Za-z0-9_-]{16,32}\.[A-Za-z0-9_-]{32,64}", Sure, 3, "https://app.sendgrid.com/settings/api_keys"),
    s("resend", "Resend key", &["re_"], r"re_[A-Za-z0-9]{8}_[A-Za-z0-9]{20,}", Likely, 3, "https://resend.com/api-keys"),
    // Money
    s("stripe", "Stripe secret key", &["sk_live_", "sk_test_", "rk_live_", "rk_test_"], r"[sr]k_(?:live|test)_[A-Za-z0-9]{16,}", Sure, 8, "https://dashboard.stripe.com/apikeys"),
    s("stripe-hook", "Webhook signing secret", &["whsec_"], r"whsec_[A-Za-z0-9+/=]{24,}", Sure, 6, "https://dashboard.stripe.com/webhooks"),
    s("shopify", "Shopify token", &["shpat_", "shpss_", "shpca_", "shppa_"], r"shp(?:at|ss|ca|pa)_[0-9a-fA-F]{32}", Sure, 6, "https://admin.shopify.com"),
    // Work tools
    s("linear", "Linear key", &["lin_api_", "lin_oauth_"], r"lin_(?:api|oauth)_[A-Za-z0-9]{32,}", Sure, 8, "https://linear.app/settings/account/security"),
    s("notion", "Notion token", &["ntn_"], r"ntn_[A-Za-z0-9]{40,}", Sure, 4, "https://www.notion.so/profile/integrations"),
    s("figma", "Figma token", &["figd_"], r"figd_[A-Za-z0-9_-]{36,}", Sure, 5, "https://www.figma.com/settings"),
    s("atlassian", "Atlassian token", &["atatt3x"], r"ATATT3x[A-Za-z0-9_=-]{60,}", Sure, 7, "https://id.atlassian.com/manage-profile/security/api-tokens"),
    s("postman", "Postman key", &["pmak-"], r"PMAK-[0-9a-f]{24}-[0-9a-f]{34}", Sure, 5, "https://go.postman.co/settings/me/api-keys"),
    s("grafana", "Grafana token", &["glsa_", "glc_"], r"(?:glsa_[A-Za-z0-9]{32}_[0-9a-f]{8}|glc_[A-Za-z0-9+/=]{40,})", Sure, 5, "https://grafana.com/orgs"),
    s("sentry", "Sentry token", &["sntrys_", "sntryu_"], r"sntry[su]_[A-Za-z0-9+/=_-]{40,}", Sure, 7, "https://sentry.io/settings/account/api/auth-tokens/"),
    s("newrelic", "New Relic key", &["nrak-"], r"NRAK-[A-Z0-9]{27}", Sure, 5, "https://one.newrelic.com/api-keys"),
    s("onepassword", "1Password service token", &["ops_eyj"], r"ops_eyJ[A-Za-z0-9_-]{60,}", Sure, 4, "https://my.1password.com/developer-tools"),
    s("age", "age private key", &["age-secret-key-1"], r"AGE-SECRET-KEY-1[A-Z0-9]{50,}", Sure, 16, ""),
    // Formats
    s("private-key", "Private key", &["private key-----", "private key block-----"], r"-----BEGIN[ A-Z0-9]*PRIVATE KEY(?: BLOCK)?-----((?:[A-Za-z0-9+/=\s:,.\-]|\\+[nrt])+?)(?:\\+[nr]|\s)*-----END", Sure, 0, ""),
    s("jwt", "Signed token (JWT)", &["eyj"], r"eyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{16,}", Likely, 3, ""),
    s("url-password", "Password in a URL", &["://"], r#"[A-Za-z][A-Za-z0-9+.-]{1,20}://[^\s:/@"'\\<>`]{0,64}:([^\s/@"'\\<>`]{4,128})@[A-Za-z0-9.\[-]"#, Likely, 0, ""),
    s("bearer", "Authorization header", &["bearer ", "authorization"], r#"(?i)(?:authorization\\*["']?\s*[:=]\s*\\*["']?\s*(?:basic|token|bearer)|\bbearer)\s+([A-Za-z0-9+/=._~-]{16,})"#, Likely, 0, ""),
];
