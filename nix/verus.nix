# rustToolchain: rust 1.100.1 with the rustc-dev and llvm-tools components.
{
  lib,
  stdenv,
  fetchzip,
  makeWrapper,
  autoPatchelfHook,
  darwin,
  zlib,
  rustToolchain,
}: let
  version = "0.2026.12.20.7c69201";
  sources = {
    aarch64-darwin = {
      asset = "arm64-macos";
      hash = "sha256-SfsUx9m3n1+uHa7W97Auz+x3gSZkqirpmLOf9/YXbsw=";
    };
    x86_64-linux = {
      asset = "x86-linux";
      hash = "sha256-+LoUNM4EI4JFPWptSbWBo6wgapLP+DgdVMxbeiurIgA=";
    };
  };
  source = sources.${stdenv.hostPlatform.system}
    or (throw "verus: no pinned asset for ${stdenv.hostPlatform.system}");
in
  stdenv.mkDerivation {
    pname = "verus";
    inherit version;
    src = fetchzip {
      url = "https://github.com/verus-lang/verus/releases/download/release/${version}/verus-${version}-${source.asset}.zip";
      inherit (source) hash;
    };

    nativeBuildInputs =
      [makeWrapper]
      ++ lib.optionals stdenv.hostPlatform.isLinux [autoPatchelfHook]
      ++ lib.optionals stdenv.hostPlatform.isDarwin [darwin.cctools darwin.sigtool];
    # autoPatchelf resolves librustc_driver and libLLVM from the toolchain.
    buildInputs = lib.optionals stdenv.hostPlatform.isLinux [stdenv.cc.cc.lib zlib rustToolchain];

    dontConfigure = true;
    dontBuild = true;
    # Keeps the metadata section of the .rlib files and proc macros, which rustc reads.
    dontStrip = true;

    installPhase =
      ''
        runHook preInstall
        mkdir -p $out/libexec/verus $out/bin
        cp -r . $out/libexec/verus/
        chmod -R u+w $out/libexec/verus
      ''
      + lib.optionalString stdenv.hostPlatform.isDarwin ''
        install_name_tool -add_rpath ${rustToolchain}/lib $out/libexec/verus/rust_verify
        codesign -f -s - $out/libexec/verus/rust_verify
      ''
      + ''
        # verus finds rust_verify, z3 and vstd.vir beside its own executable, and
        # cargo-verus finds verus the same way, so both are wrapped, never linked.
        for program in verus cargo-verus; do
          makeWrapper $out/libexec/verus/$program $out/bin/$program \
            --set VERUS_USE_RUSTUP 0 \
            --prefix PATH : ${rustToolchain}/bin
        done
        runHook postInstall
      '';

    passthru = {inherit rustToolchain;};
    meta = {
      description = "Verifier for Rust code";
      homepage = "https://github.com/verus-lang/verus";
      license = lib.licenses.mit;
      platforms = builtins.attrNames sources;
      sourceProvenance = [lib.sourceTypes.binaryNativeCode];
      mainProgram = "verus";
    };
  }
