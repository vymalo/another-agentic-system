# dacPlaneProvisioner: paths and owners

File paths are relative to the configuration file unless absolute. An owner key is the first 24 lowercase hex digits of the SHA-256 of the normalized JWT subject. In a mixed deployment, new threads for the listed owners use dac-plane and other owners the platform. A private route keeps its dac-plane tenant after an assignment change, so keep that tenant's backend configured while its threads need it.
