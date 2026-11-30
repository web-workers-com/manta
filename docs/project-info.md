# Project Info

The scripts of the project you are in, one click away. Project Info detects
the project the active pane shows (or a folder inside it) and turns its
scripts into commands that run visibly in Manta's terminal. Built into
Manta (Settings → Plugins → Project Info, on by default; scripts run in
the built-in **Terminal** plugin, so keep that on). It replaces the former
bundled Python plugin `project-info`: an installed copy is switched off at
startup and its `recent.json` is taken over. `Cargo.toml` and
`pyproject.toml` are read with a full TOML parser, compose files, Taskfiles
and `pnpm-workspace.yaml` with a full YAML parser.

## Use

- **Path-bar chip**: the kind of project and how many scripts it has, e.g.
  "Laravel · 28 scripts" or "pnpm · 11 scripts". Hover for the root and the
  detected tools; click to show or hide the panel.
- **Project panel** (right sidebar):
  - the project name, its root, the Git branch and tags such as
    "Laravel 11", "PHP ^8.2", "pnpm · Node 20", "Compose · 4 services";
  - **Open in VS Code**, **Finder**, **.env** (if there is one), and **Go to
    Root** when the pane is in a subfolder;
  - **Recent**: the last 5 scripts you ran in this project (kept in
    `recent.json` in the plugin's data folder);
  - one section per tool. Each row shows the script's name and a short
    preview of what it runs; hover for the full command, click to run it.
    Destructive scripts (marked with a warning sign) ask first;
  - a project inside another one (a package in a monorepo, a crate in a
    Cargo workspace) shows the nearest project first, then the outer one;
    workspace packages are listed and open in the pane when clicked.
- **Command palette** (⇧⌘P): **Run Project Script…** (a sheet with every
  script), **Show Project Panel** and **Re-run Last Script** (⌥⌘R; it asks
  again if the script is destructive).
- **Context menu** on a `package.json`, `composer.json`, `Makefile` (or any
  other manifest below): **Show Scripts**.

Scripts run in the terminal below the pane, in the project root (`cd` first),
as if you had typed them, so they show their output live and land in your
shell history. The panel and chip update when you navigate and when a
manifest changes (checked every second for the shown project). Remote
(SFTP/FTP) folders show "Local folders only".

## What is detected

The plugin walks up from the pane's folder and stops before `$HOME` or `/`,
after the root of the Git repository, and never looks inside
`node_modules` or `vendor` (a folder in there belongs to the project above).

| tool | files | commands |
|---|---|---|
| Laravel | `artisan` | `php artisan serve`, `migrate`, `migrate:fresh --seed` (asks first), `test`, `tinker`, `route:list`, `optimize:clear`, `queue:work`; `./vendor/bin/sail up -d` / `sail down` when Sail is installed. The Laravel version comes from `composer.lock`. Plus the app's own Artisan commands (`app/Console/Commands`, `routes/console.php`) and one section per route file (`routes/*.php`) — both read from the source, never run |
| Java | `pom.xml`, `build.gradle`, `build.gradle.kts` | Maven: `install` (`clean install`), `test`, `package`, `verify`, `dependency:tree`, `clean` (asks first), `spring-boot:run` for Spring Boot (parent, plugin or a starter), `package -P <id>` per profile; `./mvnw` when present. Gradle: `bootRun` (Spring Boot) or `run` (application), `assembleDebug`/`installDebug` (Android), `build`, `test`, `dependencies`, `tasks`, `clean`; `./gradlew` when present; plugins of the subprojects in `settings.gradle[.kts]` count. Modules/subprojects are links; Java and Spring Boot versions and the Maven coordinates go to the info |
| React | `package.json` with `react` | A tag with the version and framework (Next.js, React Router, Remix, Astro, Gatsby, Create React App, Vite) and **Open Dev Server**: `http://localhost:<port>`, the port from `--port`/`-p` in the `dev`/`start` script, `port:` in `vite.config.*`, or the framework's default |
| React Native | `package.json` with `react-native` | Expo (`expo` dependency): `npx expo start`, `run:ios`, `run:android`, `prebuild`, `install --fix`, `expo-doctor`, `eas build` per platform with `eas.json`. Bare: `npx react-native start`, `run-ios`, `run-android`, `doctor`. Both: `cd ios && pod install` with `ios/Podfile`, `open ios/<App>.xcworkspace` (else `.xcodeproj`), `open -a 'Android Studio' android` with an Android Gradle project. Tags: Expo SDK or React Native version |
| Composer | `composer.json` | `composer run-script <name>` for each script (not the event hooks like `post-autoload-dump`; `scripts-descriptions` become tooltips), `composer install`. The PHP requirement is shown |
| Node | `package.json` | `<pm> run <script>` and `<pm> install`. The package manager comes from `packageManager`, else the nearest lockfile: `pnpm-lock.yaml` → pnpm, `yarn.lock` → yarn, `bun.lockb`/`bun.lock` → bun, else npm. Node version from `.nvmrc`, `.node-version` or `engines.node`. Workspaces from `workspaces` or `pnpm-workspace.yaml` |
| Docker Compose | `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml` | `docker compose up -d`, `down`, `ps`, `logs -f`, `down -v` (asks first) and `logs -f <service>` per service |
| Rust | `Cargo.toml` | `cargo build`, `test`, `run` (one binary) or `run --bin <name>` (several, also from workspace members), `clippy`. Workspace members are listed |
| Python | `pyproject.toml`, `requirements.txt` | `[project.scripts]` (through `uv run`, `poetry run`, `pdm run`, `hatch run` or the venv), Poetry scripts, Hatch env scripts (`hatch run env:name`), PDM scripts, `pip install -r requirements.txt` (the venv's pip if there is one) and `source .venv/bin/activate` |
| Make | `Makefile`, `makefile`, `GNUmakefile` | `make <target>`; `.PHONY` and other special targets, pattern rules, targets with variables or paths are left out. `target: ## text` or a `## text` line above becomes the description |
| just | `justfile` | `just <recipe>`; private recipes (`_name`, `[private]`) are left out, comments and `[doc(…)]` are descriptions |
| Task | `Taskfile.yml` | `task <name>` with its `desc`; `internal: true` tasks are left out |

### Containers

A compose file (`compose.yaml`, `docker-compose.yml` …) is read, not run: services that mount the project folder (`./:/var/www`, `.:/app`, long syntax `source: .`) are where commands can run. PHP commands (`php`, `composer`, artisan, `vendor/bin/phpunit|pest|pint`) go to the PHP service (a PHP image, else `app`/`php`/`laravel`/`workspace`/`web`), npm/pnpm/yarn/bun/npx to a Node service if there is one (`node` or a `node:` image); web servers and databases never run commands. They are rewritten when they run: `docker compose exec [-w <mount>] <service> <command>` (`sh -c '…'` for shell syntax). Laravel Sail (`vendor/bin/sail` plus a `laravel.test` service) uses `./vendor/bin/sail artisan|composer|npm …`. Everything else (make, just, docker compose itself) stays on the Mac. The panel shows the target and its state from `docker compose ps --format json` (every 10 s while shown; Docker Desktop, OrbStack and Homebrew installs are found), offers **Start Containers** (`docker compose up -d` / `sail up -d`) and **Assign Main Container…**: the main container (PHP, Composer, Artisan) and the Node container (npm & Co.), each automatic, on this Mac, or a specific service (web servers and databases aren't offered), saved per project as `run_in` and `node_in` in `settings.json`. The status check runs `docker compose ps` in the project folder while a project with containers is shown: Compose reads the compose file (and what it includes or extends, and the project's `.env`) but no project code runs. A task that runs through Sail runs the project's own `./vendor/bin/sail` script.

### Routes

Each `routes/*.php` file (not `console.php` or `channels.php`) becomes a section listing method, URI and name of every route, as the Laravel 12/13 docs define them: verbs (including Laravel 13's `query`), `match`, `any`, `view`, `redirect`, `fallback`, `resource`/`apiResource`/`resources`/`singleton`/`apiSingleton` with `only`, `except`, `names`, `parameters`, `scoped`, `shallow`, `creatable`, `destroyable`, and groups (`prefix`, `name`, `controller`, `Route::group([...])`). The API prefix (`apiPrefix:`), the health route (`health:`) and files loaded from `withRouting(then:)` or `require` come from `bootstrap/app.php`. Clicking a GET route without parameters opens `APP_URL` + URI in the browser; any other route opens its file at its line (VS Code `code -g`, else the default app). Routes registered by packages (Filament, Livewire …) or in loops aren't in the files and aren't shown.

### Settings

Settings → Plugins → Project Info lists groups, each with its options: Laravel (standard commands, the app's own commands, routes), Composer, JavaScript, Java (Maven, Gradle), Python, Rust, Make/just/Task (each), Docker (Compose commands, running commands in the container). A group switched off hides all its options; an option switched off hides its sections. Saved in the plugin's `settings.json` as `{"groups_off": ["java"], "hidden": ["routes"]}`.

### Confirmation

A script asks before it runs when its command drops data
(`migrate:fresh/reset/refresh`, `db:wipe`, `down -v`/`--volumes`, `rm -rf`,
`git clean`, `git reset --hard`, `docker … prune`, `dropdb`, `npm publish` …)
or its name contains clean, reset, wipe, purge, destroy, drop, nuke, prune,
fresh, deploy, publish or release.

### Language

The plugin follows Manta's language (English or German, Settings →
General → Language): command and panel titles, the chip, the panel, the
confirm sheet, toasts and the built-in script descriptions switch live.
Project data stays as it is: script names, commands, descriptions from
`composer.json`, Makefiles and the like.
