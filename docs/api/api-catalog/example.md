# API catalogue: an example

Part of [the API catalogue](../api-catalog.md).

```yaml
catalog:
  baseUrl: https://chat.example.test
  apis:
    - anchor: /api
      title: Chat API
      serviceDoc:
        - { href: "https://docs.example.test/chat", type: text/html }
      status:
        - { href: /healthz }
```

The answer to `GET /.well-known/api-catalog`:

```http
HTTP/1.1 200 OK
content-type: application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"
link: <https://chat.example.test/.well-known/api-catalog>; rel="api-catalog"
cache-control: public, max-age=300

{"linkset":[
  {"anchor":"https://chat.example.test/.well-known/api-catalog",
   "item":[{"href":"https://chat.example.test/api","title":"Chat API"}]},
  {"anchor":"https://chat.example.test/api",
   "service-doc":[{"href":"https://docs.example.test/chat","type":"text/html"}],
   "status":[{"href":"https://chat.example.test/healthz"}]}
]}
```
