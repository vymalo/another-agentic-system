# orch-app: notification settings and the test push (N3d)

`src/app/settings.rs`.

- `App::notification_settings` and `set_notification_settings` read and replace the person's level (`all`, `needs_you`, `off`) and language. The only language is `en` (`SUPPORTED_LANGUAGES`). A person who never chose has `all` and `en`; the read writes nothing.
- `App::thread_notification` and `set_thread_notification` do the same for one of the person's threads, adding `inherit` (follow the person's level). A thread not the caller's is not found.
- `App::test_device` sends one push of kind `test` to the caller's device, now and in one try: no thread, no collapse key, lives `TEST_PUSH_TTL` (60 s). A device with no sealed address is `NoSealedAddress` and is kept. A service that says gone is `DeviceGone`, and the device is removed as the dispatcher removes it.
- New `DeviceRefusal` values: `InvalidLevel`, `InvalidLanguage`, `NoSealedAddress`, `DeviceGone`, `PushRefused`, `PushBusy`.

Tests: `tests/notification_settings.rs`.
