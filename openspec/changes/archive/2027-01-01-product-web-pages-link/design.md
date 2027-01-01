## Context

The owner decided on 2027-01-01 that no tracked file holds the literal Pages address. The leak check withholds a file
with that address, and the project policy cannot allow it.

## Decisions

- The README names the Pages site and says where to find its link: the About box of the repository and its Deployments.
- The owner adds the address later.
- The new test scans a fixed list of files and builds the host from parts. It leaves out the pnpm lock file, because a
  dependency's homepage there could fail the test later.
- The Pages workflow and the page stay unchanged: `deploy-pages` reports the URL, and the relative base keeps the page's
  own URLs relative.

## Not proved here

Only the first deployment proves the Pages source setting, the deploy token and environment, the page at its address,
and the Content-Security-Policy with the live wasm load.
