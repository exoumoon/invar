{ inputs, pkgs, ... }:

let
    toolchain = inputs.fenix.packages.${pkgs.stdenv.hostPlatform.system}.fromToolchainFile {
        file = ../../rust-toolchain.toml;
        sha256 = "sha256-HFQQkUqtj6HNdKJPcKX6quYNasriQ7s1tgYJ2TSCSGM=";
    };

    naersk' = pkgs.callPackage inputs.naersk {
        cargo = toolchain;
        rustc = toolchain;
    };

    version = (builtins.readFile ../../Cargo.toml |> builtins.fromTOML).workspace.package.version;
in

naersk'.buildPackage {
    name = "invar";
    pname = "invar";
    inherit version;
    src = ../..;
    nativeBuildInputs = with pkgs; [ autoPatchelfHook ];
    buildInputs = with pkgs; [ openssl.dev libgcc.lib ];
}
