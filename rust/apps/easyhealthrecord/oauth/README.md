# Client IDs for Google Drive and OneDrive

Both services only talk to programs that are registered. Without an ID, the program builds and runs,
but does not offer the service.

Put the values into `clients.env` in this folder. Git ignores that file. A build on a server can set
environment variables with the same names instead.

```
SYNC_GOOGLE_CLIENT_ID=
SYNC_GOOGLE_CLIENT_SECRET=
SYNC_MICROSOFT_CLIENT_ID=
```

Enter the plain values. The build hides them, so that they cannot be found by searching the program
file. That is no real protection: whoever wants them can get them. Never use a secret here that has
to stay secret, such as the one of a web application or the key of a service account.

## Google

In the Google Cloud console, enable the Google Drive API and add the scope
`https://www.googleapis.com/auth/drive`. Then create an OAuth client of the type "Desktop app".
It has an ID and a secret. Google does not expect a desktop program to keep that secret, but there is
no reason to publish it either.

The smaller scope `drive.file` is not enough: the program could not see folders and files that the
user has put there with a browser or another program. The full one is restricted. Until Google has
verified the project, users see a warning, and only 100 new users can log in, ever.

Keep using the ID of the Qt version, whose users have allowed the access already.

While the publishing status is "Testing", users have to log in again every seven days.

## Microsoft

In Microsoft Entra, register an application that supports personal Microsoft accounts. Under
"Authentication", add the platform "Mobile and desktop applications" with the redirect URI
`http://localhost`, and allow public client flows. Only the application (client) ID is needed. Do not
create a secret.
