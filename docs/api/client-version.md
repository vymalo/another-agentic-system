# The minimum application version

A deployment can refuse an application that is too old. The refused application shows "update the application".

## The client

Every request of the resource API (`/api/...`, signed in) carries `X-Client-Version: 2.1.0`: one to four dotted decimal numbers of at most nine digits. `2.1` and `2.1.0` are the same version. Anything else is not a version.

## The deployment

`server.minClientVersion` in [the configuration](config.md),. **Absent (the default): no client is refused and the header is never read.**

When set, a request is refused if its client states a lower version, a value that is not a version, or none. The refusal comes before identity. Health routes, public routes of a shared thread, the OAuth callback and machine routes are never asked.

## The problem

`426 Upgrade Required`, `application/problem+json`:

```json
{
  "type": "urn:vymalo:problem:client-update-required",
  "title": "Upgrade Required",
  "status": 426,
  "detail": "update the application: this deployment needs version 2.1.0 or later",
  "code": "client_update_required",
  "minClientVersion": "2.1.0"
}
```

`type` and `code` are stable: match on either. `minClientVersion` is the lowest version served. Do not retry; the request fails until the application is updated.

## Raising the minimum

A change an older application cannot follow raises `server.minClientVersion` in the same release. Applications that send no header are refused once a minimum is set, so set it only when every build in use sends it.
