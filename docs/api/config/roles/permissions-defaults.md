# Permissions no role holds by default

**No role holds `tools.user.add`, `prompts.share`, `account.link`, `account.delete` or `apikey.create` by default, and `admin` implies none of them.** A deployment lists them in the role's `permissions` (`auth.roles.<role>.permissions: [..., tools.user.add]`); a role that lists permissions gets none by itself. `GET /api/me` lists them for those who hold them. The chart does not grant `account.delete` or `apikey.create`.
