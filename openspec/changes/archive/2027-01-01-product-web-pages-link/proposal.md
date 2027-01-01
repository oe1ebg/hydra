## Why

The leak check withholds a file that holds the literal Pages address, and the policy cannot allow it. H14.24 still
requires the address in the README.

## What Changes

- H14.24 changes: the README names the Pages site of the repository and where a reader finds its link (the About box or
  Deployments). It gives no Pages address.
- The README section "Web app" says this. The test `the_readme_has_the_web_app_section` checks it.
- A new test checks that no file of the web change holds the Pages host with a subdomain.
