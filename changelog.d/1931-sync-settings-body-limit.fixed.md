- The sync service reads a `PATCH /settings` body to 64 KiB and refuses a
  larger one as `413 settings-too-large`. It read the body under the admin
  listener's archive limit (4 GiB by default), so a caller with the admin
  scope could make it buffer gigabytes before the patch was parsed.
