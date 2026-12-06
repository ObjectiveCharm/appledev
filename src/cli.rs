use crate::output::OutputFormat;
use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "appledev",
    version,
    about = "Agent-first Rust CLI for Apple Developer & App Store Connect official REST APIs",
    long_about = "Full-featured, browserless (except initial API key creation) CLI for Apple Developer Portal & App Store Connect official REST APIs. Outputs structured JSON by default with deterministic exit codes, automatic pagination, retries, dry-run previews, and schema introspection for AI agents."
)]
pub struct Cli {
    /// Named credential profile from ~/.config/appledev/config.toml
    #[arg(long, global = true, env = "APPLEDEV_PROFILE")]
    pub profile: Option<String>,

    /// Output format: json (default), jsonl, raw (untouched Apple JSON:API), table
    #[arg(long, short = 'f', global = true, value_enum)]
    pub format: Option<OutputFormat>,

    /// Shorthand for --format json
    #[arg(long, global = true)]
    pub json: bool,

    /// Compact single-line JSON output (saves tokens for agents)
    #[arg(long, global = true)]
    pub compact: bool,

    /// Comma-separated field projection (e.g. id,name,bundleId)
    #[arg(long, global = true)]
    pub select: Option<String>,

    /// Preview mutating HTTP requests (POST/PATCH/DELETE) without executing them
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Confirm destructive actions non-interactively
    #[arg(long, short = 'y', global = true)]
    pub yes: bool,

    /// Override Apple API base URL (default: https://api.appstoreconnect.apple.com)
    #[arg(long, global = true, env = "APPLEDEV_API_BASE_URL")]
    pub api_base: Option<String>,

    /// HTTP request timeout in seconds
    #[arg(long, global = true, default_value_t = 60)]
    pub timeout: u64,

    /// Verbose request logging to stderr
    #[arg(long, short = 'v', global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Args, Default)]
pub struct ListArgs {
    /// Page size limit (Apple default varies, max 200)
    #[arg(long)]
    pub limit: Option<u32>,

    /// Automatically follow links.next across all pages
    #[arg(long)]
    pub all: bool,

    /// Maximum number of pages when --all is enabled
    #[arg(long, default_value_t = 50)]
    pub max_pages: usize,

    /// Additional query filters as key=value (mapped to filter[key]=value)
    #[arg(long = "filter", value_name = "KEY=VAL")]
    pub filters: Vec<String>,

    /// Comma-separated relationships to include (mapped to include=...)
    #[arg(long)]
    pub include: Option<String>,

    /// Sort expression (e.g. -uploadedDate)
    #[arg(long)]
    pub sort: Option<String>,

    /// Sparse fieldsets as resource=f1,f2 (mapped to fields[resource]=f1,f2)
    #[arg(long = "fields", value_name = "TYPE=FIELDS")]
    pub fields: Vec<String>,
}

impl ListArgs {
    pub fn to_query(&self) -> Vec<(String, String)> {
        let mut q = Vec::new();
        if let Some(lim) = self.limit {
            q.push(("limit".into(), lim.to_string()));
        }
        for f in &self.filters {
            if let Some((k, v)) = f.split_once('=') {
                let key = if k.starts_with("filter[") {
                    k.to_string()
                } else {
                    format!("filter[{k}]")
                };
                q.push((key, v.to_string()));
            }
        }
        if let Some(ref inc) = self.include {
            q.push(("include".into(), inc.clone()));
        }
        if let Some(ref sort) = self.sort {
            q.push(("sort".into(), sort.clone()));
        }
        for f in &self.fields {
            if let Some((k, v)) = f.split_once('=') {
                let key = if k.starts_with("fields[") {
                    k.to_string()
                } else {
                    format!("fields[{k}]")
                };
                q.push((key, v.to_string()));
            }
        }
        q
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Configure and verify App Store Connect API Key authentication (browser only for initial key creation)
    Auth {
        #[command(subcommand)]
        action: AuthAction,
    },

    /// Raw official Apple REST API client (escape hatch covering 100% of /v1, /v2, Notary endpoints)
    Api(ApiArgs),

    /// Manage apps in App Store Connect
    Apps {
        #[command(subcommand)]
        action: AppsAction,
    },

    /// Manage App Store versions, localizations, review details, submissions, and release
    Versions {
        #[command(subcommand)]
        action: VersionsAction,
    },

    /// Manage builds, wait for processing, and upload IPAs/PKGs using API Key auth
    Builds {
        #[command(subcommand)]
        action: BuildsAction,
    },

    /// Manage TestFlight beta groups, testers, beta review, localizations, and feedback
    #[command(alias = "tf")]
    Testflight {
        #[command(subcommand)]
        action: TestFlightAction,
    },

    /// Fetch crash signatures, diagnostic call-stack logs, and perfPowerMetrics
    #[command(alias = "crashes")]
    Diagnostics {
        #[command(subcommand)]
        action: DiagnosticsAction,
    },

    /// Manage signing certificates (list, create from CSR or auto-generate RSA CSR, download, revoke)
    Certs {
        #[command(subcommand)]
        action: CertsAction,
    },

    /// Manage registered developer devices (UDIDs)
    Devices {
        #[command(subcommand)]
        action: DevicesAction,
    },

    /// Manage Bundle IDs (App IDs) and capabilities (iCloud, App Groups, Push, etc.)
    BundleIds {
        #[command(subcommand)]
        action: BundleIdsAction,
    },

    /// Manage provisioning profiles (list, create, download .mobileprovision, delete)
    Profiles {
        #[command(subcommand)]
        action: ProfilesAction,
    },

    /// Manage team users and invitations
    Users {
        #[command(subcommand)]
        action: UsersAction,
    },

    /// Read and reply to App Store customer reviews
    Reviews {
        #[command(subcommand)]
        action: ReviewsAction,
    },

    /// Manage In-App Purchases (v2) and Auto-Renewable Subscriptions
    Iap {
        #[command(subcommand)]
        action: IapAction,
    },

    /// Download Sales, Finance (auto-gunzip + TSV->JSON), and Analytics reports
    Reports {
        #[command(subcommand)]
        action: ReportsAction,
    },

    /// Manage Xcode Cloud products, workflows, and CI build runs
    #[command(alias = "ci")]
    XcodeCloud {
        #[command(subcommand)]
        action: XcodeCloudAction,
    },

    /// Apple Notary API v2 (submit/status/log/list/wait for macOS notarization)
    Notary {
        #[command(subcommand)]
        action: NotaryAction,
    },

    /// Print machine-readable JSON command schema for AI agent discovery
    Schema {
        /// Optional command filter (e.g. "apps", "diagnostics")
        #[arg(long)]
        command: Option<String>,
    },

    /// Print ready-to-install SKILL.md for AI agents (Claude Code / Antigravity / Codex)
    Skill,

    /// Generate shell completion scripts (bash, zsh, fish, powershell)
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

// ---------- AUTH ----------

#[derive(Debug, Subcommand)]
pub enum AuthAction {
    /// Save an App Store Connect API Key profile (optionally opens Apple's API Keys page in browser)
    Login {
        /// Profile name
        #[arg(long, default_value = "default")]
        name: String,
        /// App Store Connect API Key ID (10 characters)
        #[arg(long)]
        key_id: Option<String>,
        /// Issuer ID UUID (omit for Individual API Keys)
        #[arg(long)]
        issuer_id: Option<String>,
        /// Path to AuthKey_<KEY_ID>.p8 file
        #[arg(long)]
        key_path: Option<String>,
        /// Base64-encoded .p8 private key (alternative to --key-path)
        #[arg(long)]
        key_b64: Option<String>,
        /// Copy the .p8 key into ~/.config/appledev/keys/ (0600 permissions)
        #[arg(long)]
        copy_key: bool,
        /// Optional default Vendor Number for Sales/Finance reports
        #[arg(long)]
        vendor_number: Option<String>,
        /// Open App Store Connect API Keys page in the default browser to create/download a key
        #[arg(long)]
        open_browser: bool,
        /// Verify credentials immediately against /v1/apps?limit=1
        #[arg(long)]
        verify: bool,
    },
    /// Show active credential status (and optionally verify against Apple's REST API)
    Status {
        /// Call /v1/apps?limit=1 to verify token acceptance by Apple
        #[arg(long)]
        verify: bool,
    },
    /// Mint and print a fresh ES256 JWT (for debugging or piping to other tools)
    Token {
        /// Token lifetime in seconds (60..=1200)
        #[arg(long, default_value_t = 900)]
        ttl: i64,
        /// Optional scope entries (e.g. "GET /v1/apps")
        #[arg(long = "scope")]
        scopes: Vec<String>,
        /// Print only the raw JWT string without JSON wrapper
        #[arg(long)]
        raw: bool,
    },
    /// List configured credential profiles
    Profiles,
    /// Set default profile
    Use {
        name: String,
    },
    /// Remove a stored profile
    Remove {
        name: String,
    },
    /// Print step-by-step browser/headless API key creation instructions
    Guide {
        /// Open App Store Connect API Keys page in browser
        #[arg(long)]
        open_browser: bool,
    },
}

// ---------- RAW API ----------

#[derive(Debug, Args)]
pub struct ApiArgs {
    /// HTTP method: GET, POST, PATCH, DELETE
    pub method: String,
    /// API path (e.g. /v1/apps, /v2/inAppPurchases/...) or full URL
    pub path: String,
    /// Query parameters as key=value
    #[arg(long = "query", short = 'q', value_name = "KEY=VAL")]
    pub query: Vec<String>,
    /// JSON body string, @path/to/file.json, or "-" to read from stdin
    #[arg(long, short = 'd')]
    pub body: Option<String>,
    /// Follow links.next pagination for GET requests
    #[arg(long)]
    pub all: bool,
    /// Max pages when --all is set
    #[arg(long, default_value_t = 50)]
    pub max_pages: usize,
    /// Target Apple Notary API v2 base URL instead of App Store Connect
    #[arg(long)]
    pub notary: bool,
}

// ---------- APPS ----------

#[derive(Debug, Subcommand)]
pub enum AppsAction {
    /// List apps (supports --bundle-id, --sku, --name filters)
    List {
        #[arg(long)]
        bundle_id: Option<String>,
        #[arg(long)]
        sku: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a single app by App Store numeric ID or Bundle ID
    Get {
        /// App numeric ID or bundle identifier (e.g. com.example.app)
        app: String,
        #[arg(long)]
        include: Option<String>,
    },
    /// List App Store versions for an app
    Versions {
        app: String,
        #[arg(long)]
        platform: Option<String>,
        #[arg(long)]
        state: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List builds for an app
    Builds {
        app: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        processing_state: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get App Store territory availability (v2)
    Availability { app: String },
    /// Get app infos (categories, age rating, localizations)
    Infos {
        app: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------- VERSIONS ----------

#[derive(Debug, Subcommand)]
pub enum VersionsAction {
    /// List App Store versions for an app
    List {
        #[arg(long)]
        app: String,
        #[arg(long)]
        platform: Option<String>,
        #[arg(long)]
        state: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get an App Store version by ID
    Get {
        id: String,
        #[arg(long)]
        include: Option<String>,
    },
    /// Create a new App Store version (e.g. 1.0.3)
    Create {
        #[arg(long)]
        app: String,
        #[arg(long)]
        version: String,
        #[arg(long, default_value = "IOS")]
        platform: String,
        #[arg(long, default_value = "MANUAL")]
        release_type: String,
        #[arg(long)]
        copyright: Option<String>,
    },
    /// Update version attributes (version string, copyright, releaseType, earliestReleaseDate)
    Update {
        id: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        copyright: Option<String>,
        #[arg(long)]
        release_type: Option<String>,
        #[arg(long)]
        earliest_release_date: Option<String>,
    },
    /// Delete a version in PREPARE_FOR_SUBMISSION state
    Delete { id: String },
    /// Attach a processed build to an App Store version
    AttachBuild {
        #[arg(long)]
        version_id: String,
        #[arg(long)]
        build_id: String,
    },
    /// Trigger immediate manual release for a PENDING_DEVELOPER_RELEASE version
    Release { version_id: String },
    /// Manage version localizations (What's New, description, keywords, URLs)
    Localizations {
        #[command(subcommand)]
        action: VersionLocalizationsAction,
    },
    /// Get or update App Store Review contact/demo details
    ReviewDetail {
        #[command(subcommand)]
        action: ReviewDetailAction,
    },
    /// Manage App Store Review Submissions (create, add version, submit, cancel)
    Submissions {
        #[command(subcommand)]
        action: SubmissionsAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum VersionLocalizationsAction {
    List {
        version_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Create {
        #[arg(long)]
        version_id: String,
        #[arg(long)]
        locale: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        keywords: Option<String>,
        #[arg(long)]
        whats_new: Option<String>,
        #[arg(long)]
        promotional_text: Option<String>,
        #[arg(long)]
        support_url: Option<String>,
        #[arg(long)]
        marketing_url: Option<String>,
    },
    Update {
        localization_id: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        keywords: Option<String>,
        #[arg(long)]
        whats_new: Option<String>,
        #[arg(long)]
        promotional_text: Option<String>,
        #[arg(long)]
        support_url: Option<String>,
        #[arg(long)]
        marketing_url: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ReviewDetailAction {
    Get { version_id: String },
    Update {
        review_detail_id: String,
        #[arg(long)]
        contact_first_name: Option<String>,
        #[arg(long)]
        contact_last_name: Option<String>,
        #[arg(long)]
        contact_email: Option<String>,
        #[arg(long)]
        contact_phone: Option<String>,
        #[arg(long)]
        demo_account_name: Option<String>,
        #[arg(long)]
        demo_account_password: Option<String>,
        #[arg(long)]
        demo_account_required: Option<bool>,
        #[arg(long)]
        notes: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum SubmissionsAction {
    List {
        #[arg(long)]
        app: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a review submission, attach a version, and submit in one command
    SubmitVersion {
        #[arg(long)]
        app: String,
        #[arg(long)]
        version_id: String,
        #[arg(long, default_value = "IOS")]
        platform: String,
    },
    Cancel { submission_id: String },
}

// ---------- BUILDS ----------

#[derive(Debug, Subcommand)]
pub enum BuildsAction {
    /// List builds (optionally filtered by --app, --version, --processing-state)
    List {
        #[arg(long)]
        app: Option<String>,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        processing_state: Option<String>,
        #[arg(long)]
        expired: Option<bool>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get build details
    Get {
        id: String,
        #[arg(long)]
        include: Option<String>,
    },
    /// Update build attributes (expire or set usesNonExemptEncryption)
    Update {
        id: String,
        #[arg(long)]
        expired: Option<bool>,
        #[arg(long)]
        uses_non_exempt_encryption: Option<bool>,
    },
    /// Poll a build until processingState becomes VALID, FAILED, or INVALID
    Wait {
        id: String,
        #[arg(long, default_value_t = 15)]
        interval_secs: u64,
        #[arg(long, default_value_t = 1800)]
        timeout_secs: u64,
    },
    /// Upload an .ipa or .pkg via xcrun altool using your configured App Store Connect API Key (no browser/password)
    Upload {
        /// Path to .ipa or .pkg file
        file: String,
        /// Platform: ios, macos, appletvos, xros
        #[arg(long, default_value = "ios")]
        platform: String,
        /// Only validate without uploading
        #[arg(long)]
        validate_only: bool,
    },
    /// Get build beta detail (TestFlight internal/external state)
    BetaDetail { id: String },
    /// List pre-release versions (TestFlight trains)
    PreReleaseVersions {
        #[arg(long)]
        app: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------- TESTFLIGHT ----------

#[derive(Debug, Subcommand)]
pub enum TestFlightAction {
    Groups {
        #[command(subcommand)]
        action: BetaGroupsAction,
    },
    Testers {
        #[command(subcommand)]
        action: BetaTestersAction,
    },
    /// Submit a build for External TestFlight Beta App Review
    SubmitBetaReview { build_id: String },
    /// Get Beta App Review submission status for a build
    BetaReviewStatus { build_id: String },
    /// Manage TestFlight What's New (betaBuildLocalizations)
    Localizations {
        #[command(subcommand)]
        action: BetaLocalizationsAction,
    },
    /// Inspect TestFlight beta feedback (screenshots and crash submissions)
    Feedback {
        #[arg(long)]
        app: String,
        /// Kind: crashes or screenshots
        #[arg(long, default_value = "crashes")]
        kind: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

#[derive(Debug, Subcommand)]
pub enum BetaGroupsAction {
    List {
        #[arg(long)]
        app: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    Create {
        #[arg(long)]
        app: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        public_link_enabled: Option<bool>,
        #[arg(long)]
        public_link_limit: Option<u32>,
        #[arg(long)]
        feedback_enabled: Option<bool>,
    },
    Delete { id: String },
    AddBuild {
        #[arg(long)]
        group_id: String,
        #[arg(long)]
        build_id: String,
    },
    RemoveBuild {
        #[arg(long)]
        group_id: String,
        #[arg(long)]
        build_id: String,
    },
    Builds {
        group_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

#[derive(Debug, Subcommand)]
pub enum BetaTestersAction {
    List {
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        app: Option<String>,
        #[arg(long)]
        group_id: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Invite {
        #[arg(long)]
        email: String,
        #[arg(long)]
        first_name: Option<String>,
        #[arg(long)]
        last_name: Option<String>,
        #[arg(long = "group-id")]
        group_ids: Vec<String>,
    },
    Delete { id: String },
}

#[derive(Debug, Subcommand)]
pub enum BetaLocalizationsAction {
    List {
        build_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Set {
        #[arg(long)]
        build_id: String,
        #[arg(long, default_value = "en-US")]
        locale: String,
        #[arg(long)]
        whats_new: String,
    },
}

// ---------- DIAGNOSTICS / CRASHES ----------

#[derive(Debug, Subcommand)]
pub enum DiagnosticsAction {
    /// List diagnostic signatures (crashes, hangs, disk writes) for a build or the latest build of an app
    Signatures {
        /// Build ID (or omit and pass --app to inspect the latest build)
        #[arg(long)]
        build: Option<String>,
        /// App ID or Bundle ID (resolves latest build when --build is omitted)
        #[arg(long)]
        app: Option<String>,
        /// Filter by diagnosticType: DISK_WRITES, HANGS, LAUNCHES
        #[arg(long)]
        diagnostic_type: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Download detailed diagnostic call-stack logs for a diagnostic signature
    Logs {
        signature_id: String,
        #[arg(long)]
        limit: Option<u32>,
    },
    /// Fetch Xcode Organizer perfPowerMetrics (crashes/terminations, launch, hang, memory, battery)
    Metrics {
        /// App ID or Bundle ID
        #[arg(long)]
        app: Option<String>,
        /// Specific Build ID (optional; if omitted fetches app-level metrics)
        #[arg(long)]
        build: Option<String>,
        /// Filter metricType: DISK, HANG, BATTERY, LAUNCH, MEMORY, ANIMATION, TERMINATION
        #[arg(long)]
        metric_type: Option<String>,
        /// Filter platform: IOS
        #[arg(long)]
        platform: Option<String>,
        /// Filter deviceType (e.g. iPhone16,1)
        #[arg(long)]
        device_type: Option<String>,
    },
}

// ---------- CERTIFICATES ----------

#[derive(Debug, Subcommand)]
pub enum CertsAction {
    List {
        #[arg(long)]
        cert_type: Option<String>,
        #[arg(long)]
        display_name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    /// Create a signing certificate from a CSR file, or auto-generate an RSA-2048 key + CSR
    Create {
        /// Certificate type (e.g. IOS_DEVELOPMENT, IOS_DISTRIBUTION, DEVELOPMENT, DISTRIBUTION, MAC_APP_DISTRIBUTION)
        #[arg(long)]
        cert_type: String,
        /// Path to an existing PEM CSR file
        #[arg(long)]
        csr: Option<String>,
        /// Auto-generate RSA-2048 private key + CSR via openssl, saving the private key to this path
        #[arg(long)]
        generate_key_out: Option<String>,
        /// Common Name (CN) when auto-generating a CSR
        #[arg(long, default_value = "appledev")]
        common_name: String,
        /// Optional path to save the issued DER .cer certificate
        #[arg(long)]
        out_cer: Option<String>,
    },
    /// Download certificate content as DER (.cer) or PEM
    Download {
        id: String,
        #[arg(long, short = 'o')]
        out: String,
        #[arg(long)]
        pem: bool,
    },
    /// Revoke a certificate
    Revoke { id: String },
}

// ---------- DEVICES ----------

#[derive(Debug, Subcommand)]
pub enum DevicesAction {
    List {
        #[arg(long)]
        platform: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        udid: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    Register {
        #[arg(long)]
        name: String,
        #[arg(long)]
        udid: String,
        /// IOS or MAC_OS
        #[arg(long, default_value = "IOS")]
        platform: String,
    },
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// ENABLED or DISABLED
        #[arg(long)]
        status: Option<String>,
    },
}

// ---------- BUNDLE IDS ----------

#[derive(Debug, Subcommand)]
pub enum BundleIdsAction {
    List {
        #[arg(long)]
        identifier: Option<String>,
        #[arg(long)]
        platform: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get {
        id: String,
        #[arg(long)]
        include: Option<String>,
    },
    Create {
        #[arg(long)]
        identifier: String,
        #[arg(long)]
        name: String,
        /// IOS, MAC_OS, or UNIVERSAL
        #[arg(long, default_value = "IOS")]
        platform: String,
        #[arg(long)]
        seed_id: Option<String>,
    },
    Update {
        id: String,
        #[arg(long)]
        name: String,
    },
    Delete { id: String },
    Capabilities {
        #[command(subcommand)]
        action: CapabilitiesAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum CapabilitiesAction {
    List {
        bundle_id_resource: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Enable {
        #[arg(long)]
        bundle_id_resource: String,
        /// CapabilityType (e.g. ICLOUD, APP_GROUPS, PUSH_NOTIFICATIONS, ASSOCIATED_DOMAINS, APPLE_ID_AUTH)
        #[arg(long)]
        capability_type: String,
        /// Optional JSON settings array for capability configuration
        #[arg(long)]
        settings_json: Option<String>,
    },
    Disable { capability_id: String },
}

// ---------- PROFILES ----------

#[derive(Debug, Subcommand)]
pub enum ProfilesAction {
    List {
        #[arg(long)]
        profile_type: Option<String>,
        #[arg(long)]
        state: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get {
        id: String,
        #[arg(long)]
        include: Option<String>,
    },
    Create {
        #[arg(long)]
        name: String,
        /// e.g. IOS_APP_DEVELOPMENT, IOS_APP_STORE, IOS_APP_ADHOC, MAC_APP_STORE
        #[arg(long)]
        profile_type: String,
        /// Bundle ID resource ID (from `bundle-ids list`)
        #[arg(long)]
        bundle_id: String,
        /// One or more Certificate resource IDs
        #[arg(long = "cert", required = true)]
        cert_ids: Vec<String>,
        /// Zero or more Device resource IDs (required for Development / Ad Hoc)
        #[arg(long = "device")]
        device_ids: Vec<String>,
        /// Optional output path to save the decoded .mobileprovision file
        #[arg(long)]
        out: Option<String>,
    },
    /// Download a provisioning profile to disk (or Xcode's Provisioning Profiles folder with --install-xcode)
    Download {
        id: String,
        #[arg(long, short = 'o')]
        out: Option<String>,
        /// Install directly into ~/Library/Developer/Xcode/UserData/Provisioning Profiles/<UUID>.mobileprovision
        #[arg(long)]
        install_xcode: bool,
    },
    Delete { id: String },
}

// ---------- USERS ----------

#[derive(Debug, Subcommand)]
pub enum UsersAction {
    List {
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        username: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    Update {
        id: String,
        #[arg(long = "role")]
        roles: Vec<String>,
        #[arg(long)]
        all_apps_visible: Option<bool>,
        #[arg(long)]
        provisioning_allowed: Option<bool>,
    },
    Delete { id: String },
    Invitations {
        #[command(subcommand)]
        action: UserInvitationsAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum UserInvitationsAction {
    List {
        #[command(flatten)]
        list: ListArgs,
    },
    Invite {
        #[arg(long)]
        email: String,
        #[arg(long)]
        first_name: String,
        #[arg(long)]
        last_name: String,
        #[arg(long = "role", required = true)]
        roles: Vec<String>,
        #[arg(long)]
        all_apps_visible: bool,
        #[arg(long)]
        provisioning_allowed: bool,
    },
    Cancel { invitation_id: String },
}

// ---------- REVIEWS ----------

#[derive(Debug, Subcommand)]
pub enum ReviewsAction {
    List {
        #[arg(long)]
        app: String,
        #[arg(long)]
        rating: Option<String>,
        #[arg(long)]
        territory: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    Respond {
        #[arg(long)]
        review_id: String,
        #[arg(long)]
        body: String,
    },
    DeleteResponse { response_id: String },
}

// ---------- IAP & SUBSCRIPTIONS ----------

#[derive(Debug, Subcommand)]
pub enum IapAction {
    List {
        #[arg(long)]
        app: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Get { id: String },
    Create {
        #[arg(long)]
        app: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        product_id: String,
        /// CONSUMABLE, NON_CONSUMABLE, or NON_RENEWING_SUBSCRIPTION
        #[arg(long)]
        iap_type: String,
        #[arg(long)]
        review_note: Option<String>,
    },
    Delete { id: String },
    SubscriptionGroups {
        #[arg(long)]
        app: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Subscriptions {
        #[arg(long)]
        group_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------- REPORTS ----------

#[derive(Debug, Subcommand)]
pub enum ReportsAction {
    /// Download Sales report (auto-gunzips and converts TSV to JSON array unless --raw-tsv or --out)
    Sales {
        #[arg(long)]
        vendor_number: Option<String>,
        /// SALES, PRE_ORDER, NEWSSTAND, SUBSCRIPTION, SUBSCRIPTION_EVENT, SUBSCRIBER, SUBSCRIPTION_OFFER_CODE_REDEMPTION
        #[arg(long, default_value = "SALES")]
        report_type: String,
        /// SUMMARY, DETAILED, SUMMARY_INSTALL_TYPE, SUMMARY_TERRITORY, SUMMARY_CHANNEL
        #[arg(long, default_value = "SUMMARY")]
        report_sub_type: String,
        /// DAILY, WEEKLY, MONTHLY, YEARLY
        #[arg(long, default_value = "DAILY")]
        frequency: String,
        /// Date string (YYYY-MM-DD, YYYY-MM, or YYYY)
        #[arg(long)]
        report_date: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long, short = 'o')]
        out: Option<String>,
    },
    /// Download Finance report (auto-gunzips TSV to JSON)
    Finance {
        #[arg(long)]
        vendor_number: Option<String>,
        /// Region code (e.g. US, EU, ZZ)
        #[arg(long, default_value = "ZZ")]
        region_code: String,
        /// FINANCIAL or FINANCE_DETAIL
        #[arg(long, default_value = "FINANCIAL")]
        report_type: String,
        /// Fiscal YYYY-MM
        #[arg(long)]
        report_date: String,
        #[arg(long, short = 'o')]
        out: Option<String>,
    },
    /// App Store Connect Analytics Reports API
    Analytics {
        #[command(subcommand)]
        action: AnalyticsAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum AnalyticsAction {
    ListRequests {
        #[arg(long)]
        app: String,
        #[command(flatten)]
        list: ListArgs,
    },
    CreateRequest {
        #[arg(long)]
        app: String,
        /// ONE_TIME_SNAPSHOT or ONGOING
        #[arg(long, default_value = "ONGOING")]
        access_type: String,
    },
    Reports {
        request_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Instances {
        report_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Segments {
        instance_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------- XCODE CLOUD ----------

#[derive(Debug, Subcommand)]
pub enum XcodeCloudAction {
    Products {
        #[command(flatten)]
        list: ListArgs,
    },
    Workflows {
        product_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Builds {
        workflow_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    GetBuild { build_run_id: String },
    StartBuild {
        #[arg(long)]
        workflow_id: String,
        #[arg(long)]
        git_ref_id: Option<String>,
        #[arg(long)]
        clean: bool,
    },
    Issues {
        build_action_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    Artifacts {
        build_action_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------- NOTARY API V2 ----------

#[derive(Debug, Subcommand)]
pub enum NotaryAction {
    /// List previous Notary API v2 submissions
    List,
    /// Get status of a Notary API v2 submission
    Status { submission_id: String },
    /// Fetch the developer log JSON for a Notary API v2 submission
    Log { submission_id: String },
    /// Poll a Notary submission until Accepted, Invalid, or Rejected
    Wait {
        submission_id: String,
        #[arg(long, default_value_t = 10)]
        interval_secs: u64,
        #[arg(long, default_value_t = 1800)]
        timeout_secs: u64,
    },
    /// Submit a macOS artifact (.zip/.dmg/.pkg) via xcrun notarytool using your configured API Key
    Submit {
        file: String,
        #[arg(long)]
        wait: bool,
    },
}
