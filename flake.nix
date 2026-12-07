{
  description = "Rintawa desktop shell: a native window around the local Host";

  # A tarball URL avoids the unauthenticated GitHub API when locking the flake;
  # `flake.lock` pins the exact commit afterwards.
  inputs.nixpkgs.url = "https://github.com/NixOS/nixpkgs/archive/refs/heads/nixos-unstable.tar.gz";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAll = nixpkgs.lib.genAttrs systems;

      # Core revision the shell is built against. Bump it together with the RTW
      # packages the shell installs on first start.
      coreRevision = "89e0eb508782a79faa5f00d755f1a18b1f9f35f4";
    in
    {
      packages = forAll (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          inherit (pkgs) lib;

          # The Host is a plain binary: no toolkit, no display.
          coreSource = pkgs.fetchFromGitHub {
            owner = "martrtr";
            repo = "rintawa";
            rev = coreRevision;
            hash = "sha256-oP63Yfl+bH6DLmNxESlCgd5aK7ZK1ItCa2BBRk7aezg=";
          };

          rintawa-core = pkgs.rustPlatform.buildRustPackage {
            pname = "rintawa";
            version = "0.0.1";
            src = coreSource;
            cargoLock.lockFile = "${coreSource}/Cargo.lock";
            doCheck = false;
            # zstd-sys probes the system library through pkg-config; without the
            # binary the build fails instead of falling back to the bundled copy.
            nativeBuildInputs = with pkgs; [ pkg-config ];
            buildInputs = with pkgs; [ zstd sqlite ];
            # Without the sandbox the builder's HOME points at a path that must not
            # survive between builds; keep it inside the build directory.
            preBuild = "export HOME=$TMPDIR";

            # Size-oriented release profile without touching the core repository.
            # LTO is deliberately absent: its peak memory exceeds the 4 GiB this
            # container has and the OOM killer takes the whole machine down.
            env = {
              CARGO_PROFILE_RELEASE_OPT_LEVEL = "z";
              CARGO_PROFILE_RELEASE_PANIC = "abort";
              CARGO_PROFILE_RELEASE_STRIP = "symbols";
              CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "1";
            };
            meta = {
              description = "Local-first runtime for persistent interactive Worlds";
              license = lib.licenses.gpl3Only;
              mainProgram = "rintawa";
            };
          };

          # The shell owns only the process and the window; the interface stays a
          # set of RTW packages served by the Host.
          shellSource = lib.cleanSourceWith {
            src = ./.;
            filter =
              path: type:
              let
                name = baseNameOf (toString path);
              in
              !(type == "directory" && (name == "target" || name == ".git" || name == "result"));
          };

          rintawa-desktop = pkgs.rustPlatform.buildRustPackage {
            pname = "rintawa-desktop";
            version = "0.1.0";
            src = shellSource;
            # Build the shell crate as its own workspace: `cargoRoot` alone leaves
            # the library crate as the build target.
            sourceRoot = "source/app";
            cargoLock.lockFile = ./app/Cargo.lock;
            doCheck = false;
            preBuild = "export HOME=$TMPDIR";

            # `cargoInstallHook` does not pick up the binary from a `cargoRoot`
            # workspace, so install the built executable explicitly.
            installPhase = ''
              runHook preInstall
              mkdir -p $out/bin
              binary=$(find . -type f -name rintawa-desktop -path '*/release/*' | head -n 1)
              test -n "$binary"
              cp "$binary" $out/bin/
              runHook postInstall
            '';

            nativeBuildInputs = with pkgs; [
              pkg-config
              wrapGAppsHook3
            ];
            buildInputs = with pkgs; [
              glib
              gtk3
              webkitgtk_4_1
              libsoup_3
              librsvg
              cairo
              pango
              gdk-pixbuf
              atk
            ];

            # `wrapGAppsHook3` wraps the binary during fixup; add the Host path to
            # the same wrapper instead of wrapping it a second time.
            preFixup = ''
              gappsWrapperArgs+=(--set RINTAWA_BINARY ${rintawa-core}/bin/rintawa)
            '';

            meta = {
              description = "Desktop shell for Rintawa";
              license = lib.licenses.gpl3Only;
              mainProgram = "rintawa-desktop";
            };
          };
        in
        {
          default = rintawa-desktop;
          inherit rintawa-core rintawa-desktop;
        }
      );

      devShells = forAll (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              rustc
              rustfmt
              clippy
              pkg-config
              gtk3
              webkitgtk_4_1
              libsoup_3
              librsvg
              nodejs
            ];
          };
        }
      );

      formatter = forAll (system: (import nixpkgs { inherit system; }).nixfmt-rfc-style);
    };
}
