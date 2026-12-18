# Notification settings

[Index](../reference.md).

A person's own push devices. No address is in an answer.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `getNotificationSettings` | query | Reads the person's push level and language: all and en until they change them. | none | `NotificationSettings` |
| `putNotificationSettings` | mutation | Replaces the person's push level and language. | `body`: `NotificationSettingsRequest` | `NotificationSettings` |
| `getNotification` | query | Reads one of the person's own notifications by id: kind, thread id, count and time, never a word of the thread. | `notificationId`: `String` | `NotificationView` |
| `getThreadNotifications` | query | Reads the push level of one of the person's threads: inherit until they set one. | `threadId`: `String` | `ThreadNotification` |
| `putThreadNotifications` | mutation | Sets the push level of one of the person's threads, or inherit to follow the person's. | `threadId`: `String`, `body`: `ThreadNotificationRequest` | `ThreadNotification` |
