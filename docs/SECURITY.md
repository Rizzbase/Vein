# Security

Vein proof 0.0.1 reads a local HTML file named by the user and writes an SVG. It runs no script and opens no network connection.

Future web content is hostile by default. Parser limits, memory limits, process isolation, capability grants and fuzzing must land before general web browsing.

Report issues privately to hello@rizzbase.tech. Do not disclose publicly until a fix window is agreed.

## Proof 0.0.2, 25 December 2026

Network fetch is HTTP only with a 2 MiB body cap, 5 redirect cap, 15 second
timeouts, no cookies sent or stored, credentials in URLs refused. HTTPS
returns an explicit not integrated error instead of downgrading. Scripts
are counted, never executed. Shell state holds no credentials.
