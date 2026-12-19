{ config, lib, ... }:
let
  cfg = config.programs.meniscus;
in
{
  options.programs.meniscus.reducedMotion = lib.mkOption {
    type = lib.types.nullOr lib.types.bool;
    default = null;
    description = "Set reduced motion for all users. Leave unset to allow local changes.";
  };
  config = lib.mkIf (cfg.reducedMotion != null) {
    environment.etc."meniscus/policy.json".text = builtins.toJSON {
      reducedMotion = cfg.reducedMotion;
    };
  };
}
