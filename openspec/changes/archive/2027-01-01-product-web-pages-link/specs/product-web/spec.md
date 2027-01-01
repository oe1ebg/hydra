## MODIFIED Requirements

### Requirement: H14.24 README
The README SHALL have a section "Web app" that says the page is on the GitHub Pages site of this repository and where a reader finds its link: the About box of the repository and its Deployments. It SHALL write no Pages address. It SHALL say that the page shows the shared view only, with no decoded table, that the file stays in the browser and that the page does not connect to a radio.

Tests: `the_readme_has_the_web_app_section`, `the_pages_host_is_never_written_with_a_subdomain`

#### Scenario: Section
- **WHEN** the README is read
- **THEN** the section Web app names GitHub Pages, the About box and Deployments, has no Pages address and has the statements

#### Scenario: No subdomain of the Pages host
- **WHEN** the README, the Pages workflow, the web sources, the spec and its archived changes are scanned
- **THEN** none holds the Pages host with a subdomain
