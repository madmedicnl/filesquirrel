{
  description = "filesquirrel terminal file manager";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      # Keep these outputs aligned with the native Nix CI matrix.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          filesquirrel = pkgs.callPackage ./nix/package.nix { };
        in
        {
          inherit filesquirrel;
          default = filesquirrel;
        }
      );

      checks = forAllSystems (system: {
        filesquirrel-tests = self.packages.${system}.filesquirrel.overrideAttrs (_: {
          # Tests mutate process-wide environment variables across several modules.
          doCheck = true;
        });
      });
    };
}
