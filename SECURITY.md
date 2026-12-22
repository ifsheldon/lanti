# Security

Please report a vulnerability in private, not in a public issue: on GitHub, open the repository's
**Security** tab and choose **Report a vulnerability**. English and Chinese are both fine.

Say what you found, the version (About, or `lanti --version`), your system, and how to make it
happen. If a file is needed, attach it there.

Reports we want most:

- a PDF, a reference file or a project folder that runs code, reads or writes outside the project,
  or makes the app send something it shouldn't;
- a web page that gets the app's local service for the browser extension to save, read or change
  something;
- a way around the checks on an update or a download;
- a redaction that leaves the hidden text in the file.

The PDF engine comes from [Darkline](https://github.com/anomalyco/darkline). If the problem is
there, we'll pass it on, and credit you if you like.

Only the latest release gets fixes.
