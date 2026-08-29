//! The curated `rails new` option catalog.
//!
//! Options are grouped and described by hand so the UI can present them in a
//! sensible order with readable labels. [`crate::verify`] cross-checks this
//! catalog against `rails new --help` at runtime so drift is visible rather
//! than silent.

/// What kind of value an option carries.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// A presence-only switch, e.g. `--skip-git`.
    Flag,
    /// A `--flag=value` option with a fixed set of values.
    Choice {
        values: &'static [&'static str],
        /// The value Rails uses when the flag is omitted, if any.
        default: Option<&'static str>,
    },
    /// A `--flag=value` option taking free text.
    Text { placeholder: &'static str },
}

/// A single `rails new` option.
#[derive(Debug, Clone, Copy)]
pub struct Opt {
    /// Long form, e.g. `--skip-git`. Empty for the positional APP_PATH.
    pub flag: &'static str,
    /// Short form as printed by `rails new --help`, e.g. `-G`.
    pub short: Option<&'static str>,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// Other long spellings `rails new` accepts for this same option.
    pub aliases: &'static [&'static str],
    /// True for APP_PATH, which is passed as a bare argument.
    pub positional: bool,
}

/// A named set of related options.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    pub name: &'static str,
    pub blurb: &'static str,
    pub opts: &'static [Opt],
}

const fn flag(flag: &'static str, short: Option<&'static str>, label: &'static str, help: &'static str) -> Opt {
    Opt { flag, short, label, help, kind: Kind::Flag, aliases: &[], positional: false }
}

const fn choice(
    flag: &'static str,
    short: Option<&'static str>,
    label: &'static str,
    help: &'static str,
    values: &'static [&'static str],
    default: Option<&'static str>,
) -> Opt {
    Opt { flag, short, label, help, kind: Kind::Choice { values, default }, aliases: &[], positional: false }
}

const fn text(
    flag: &'static str,
    short: Option<&'static str>,
    label: &'static str,
    help: &'static str,
    placeholder: &'static str,
) -> Opt {
    Opt { flag, short, label, help, kind: Kind::Text { placeholder }, aliases: &[], positional: false }
}

const APPLICATION: &[Opt] = &[
    Opt {
        flag: "",
        short: None,
        label: "APP_PATH",
        help: "Where to generate the application. Relative or absolute; the last path \
               segment becomes the application name unless --name overrides it.",
        kind: Kind::Text { placeholder: "path/to/app" },
        aliases: &[],
        positional: true,
    },
    text("--name", Some("-n"), "App name", "Name of the app, when it should differ from the directory name.", "NAME"),
    text("--ruby", Some("-r"), "Ruby binary", "Path to the Ruby binary of your choice. Defaults to the Ruby running the generator.", "PATH"),
    text("--template", Some("-m"), "App template", "Path or URL to an application template to apply after generation.", "TEMPLATE_OR_URL"),
];

const PRESETS: &[Opt] = &[
    flag("--api", None, "API only", "Preconfigure a smaller stack for API-only apps: no views, assets, or browser middleware."),
    flag("--minimal", None, "Minimal", "Preconfigure a minimal Rails app, skipping most optional frameworks and tooling."),
    flag("--edge", None, "Edge Rails", "Point the Gemfile at the current stable branch on the Rails repository."),
    Opt {
        aliases: &["--master"],
        ..flag("--main", None, "Rails main", "Point the Gemfile at the Rails repository main branch. Also spelled --master.")
    },
    flag("--dev", None, "Local checkout", "Point the Gemfile at your local Rails checkout. For working on Rails itself."),
];

const DATABASE: &[Opt] = &[
    choice(
        "--database",
        Some("-d"),
        "Database",
        "Preconfigure the app for the selected database: config/database.yml plus the matching gem.",
        &["sqlite3", "postgresql", "mysql", "trilogy", "mariadb-mysql", "mariadb-trilogy"],
        Some("sqlite3"),
    ),
    flag("--skip-active-record", Some("-O"), "Skip Active Record", "Skip Active Record files entirely. Leaves the app without a database layer."),
    flag("--skip-solid", None, "Skip Solid adapters", "Skip Solid Cache, Solid Queue, and Solid Cable setup (all database-backed)."),
];

const FRONTEND: &[Opt] = &[
    Opt {
        aliases: &["--js"],
        ..choice(
            "--javascript",
            Some("-j"),
            "JavaScript",
            "Choose the JavaScript bundling approach.",
            &["importmap", "bun", "esbuild", "rollup", "webpack"],
            Some("importmap"),
        )
    },
    choice(
        "--css",
        Some("-c"),
        "CSS processor",
        "Choose a CSS processor. Omit for plain CSS. See github.com/rails/cssbundling-rails for more.",
        &["tailwind", "bootstrap", "bulma", "postcss", "sass"],
        None,
    ),
    flag("--skip-javascript", Some("-J"), "Skip JavaScript", "Skip JavaScript files. Implies no Hotwire and no JS bundler."),
    flag("--skip-hotwire", None, "Skip Hotwire", "Skip the Hotwire (Turbo + Stimulus) integration."),
    flag("--skip-asset-pipeline", Some("-A"), "Skip asset pipeline", "Skip the asset pipeline (Propshaft) setup."),
    flag("--skip-jbuilder", None, "Skip Jbuilder", "Skip the jbuilder gem used for JSON view templates."),
];

const FRAMEWORKS: &[Opt] = &[
    flag("--skip-action-mailer", Some("-M"), "Skip Action Mailer", "Skip Action Mailer files."),
    flag("--skip-action-mailbox", None, "Skip Action Mailbox", "Skip the Action Mailbox gem for routing inbound email."),
    flag("--skip-action-text", None, "Skip Action Text", "Skip the Action Text gem for rich text content."),
    flag("--skip-active-job", None, "Skip Active Job", "Skip Active Job, the background job framework."),
    flag("--skip-active-storage", None, "Skip Active Storage", "Skip Active Storage files for file uploads and attachments."),
    flag("--skip-action-cable", Some("-C"), "Skip Action Cable", "Skip Action Cable files for WebSockets."),
];

const TESTING: &[Opt] = &[
    flag("--skip-test", Some("-T"), "Skip tests", "Skip test files entirely."),
    flag("--skip-system-test", None, "Skip system tests", "Skip system test files (Capybara + Selenium browser tests)."),
    flag("--skip-rubocop", None, "Skip RuboCop", "Skip the rubocop-rails-omakase style setup."),
    flag("--skip-brakeman", None, "Skip Brakeman", "Skip the Brakeman static security scanner setup."),
    flag("--skip-bundler-audit", None, "Skip bundler-audit", "Skip the bundler-audit dependency vulnerability scanner setup."),
    flag("--skip-ci", None, "Skip CI", "Skip the generated GitHub Actions CI workflow files."),
];

const DEPLOYMENT: &[Opt] = &[
    flag("--skip-docker", None, "Skip Docker", "Skip Dockerfile, .dockerignore, and bin/docker-entrypoint."),
    flag("--skip-kamal", None, "Skip Kamal", "Skip the Kamal deployment setup."),
    flag("--skip-thruster", None, "Skip Thruster", "Skip the Thruster HTTP asset caching/compression proxy."),
    flag("--devcontainer", None, "Devcontainer", "Generate .devcontainer files for VS Code / GitHub Codespaces."),
];

const PROJECT_FILES: &[Opt] = &[
    flag("--skip-git", Some("-G"), "Skip git", "Skip git init, .gitignore, and .gitattributes."),
    flag("--skip-keeps", None, "Skip .keep files", "Skip the .keep files that hold otherwise-empty directories in source control."),
    flag("--skip-decrypted-diffs", None, "Skip decrypted diffs", "Don't configure git to show decrypted diffs of encrypted credentials."),
    flag("--skip-bootsnap", None, "Skip Bootsnap", "Skip the bootsnap gem that caches boot-time work."),
    flag("--skip-dev-gems", None, "Skip dev gems", "Skip development gems such as web-console."),
    flag("--skip-namespace", None, "Skip namespace", "Skip namespace. Affects only isolated engines."),
    flag("--skip-collision-check", None, "Skip collision check", "Skip the check for names that collide with existing constants."),
];

const BUNDLER: &[Opt] = &[
    flag("--skip-bundle", Some("-B"), "Skip bundle install", "Don't run bundle install after generating the app."),
    text("--rc", None, "Custom rc file", "Path to a file containing extra command-line options for the rails command.", "PATH"),
    flag("--no-rc", None, "Ignore .railsrc", "Skip loading extra options from ~/.railsrc (or $XDG_CONFIG_HOME/rails/railsrc)."),
];

const RUNTIME: &[Opt] = &[
    flag("--force", Some("-f"), "Force", "Overwrite files that already exist."),
    flag("--pretend", Some("-p"), "Dry run", "Run but do not make any changes. Useful for previewing what would be generated."),
    flag("--quiet", Some("-q"), "Quiet", "Suppress status output."),
    flag("--skip", Some("-s"), "Skip existing", "Skip files that already exist rather than prompting."),
];

/// Every option group, in the order the UI presents them.
pub const GROUPS: &[Group] = &[
    Group { name: "Application", blurb: "Where and what to generate", opts: APPLICATION },
    Group { name: "Presets", blurb: "Broad stack shape and Rails source", opts: PRESETS },
    Group { name: "Database", blurb: "Active Record and database adapters", opts: DATABASE },
    Group { name: "Frontend", blurb: "JavaScript, CSS, and assets", opts: FRONTEND },
    Group { name: "Frameworks", blurb: "Optional Rails frameworks to skip", opts: FRAMEWORKS },
    Group { name: "Testing & QA", blurb: "Tests, linting, and security scanners", opts: TESTING },
    Group { name: "Deployment", blurb: "Docker, Kamal, and dev containers", opts: DEPLOYMENT },
    Group { name: "Project files", blurb: "Git and generated housekeeping files", opts: PROJECT_FILES },
    Group { name: "Bundler & rc", blurb: "Bundling and .railsrc handling", opts: BUNDLER },
    Group { name: "Runtime", blurb: "How the generator itself behaves", opts: RUNTIME },
];

/// Every long flag the catalog knows about, aliases included, excluding the
/// positional argument.
pub fn known_flags() -> Vec<&'static str> {
    GROUPS
        .iter()
        .flat_map(|g| g.opts.iter())
        .flat_map(|o| std::iter::once(o.flag).chain(o.aliases.iter().copied()))
        .filter(|f| !f.is_empty())
        .collect()
}

/// Flags this catalog can actually emit, i.e. excluding alias spellings.
pub fn canonical_flags() -> Vec<&'static str> {
    GROUPS.iter().flat_map(|g| g.opts.iter()).map(|o| o.flag).filter(|f| !f.is_empty()).collect()
}
