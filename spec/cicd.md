# CI detection (`cicd.*`, `vcs.*`)

When telemetry is enabled, both libraries look for a known CI system in the
environment and add the attributes below to the **root span**. When
telemetry is off, nothing is read. Detection costs one or two `getenv`
calls per provider plus one per attribute of the detected provider.

Attribute names follow the OpenTelemetry semantic conventions registry
(`cicd.*` and `vcs.*`, release candidate as of 2026-12-31), plus one
library attribute, `nospan.ci.provider`, because semconv has no attribute
naming the CI system.

## Rules

1. **Detection.** Providers are tried in the order of the table below. The
   first whose detection variable has one of the listed values (compared
   case-insensitively, after trimming spaces) wins. Only that provider's
   rows apply.
2. **Values.** Each row gives one or more templates, separated by `else`.
   A template is literal text with `${VAR}` references. A template applies
   only if every variable it references is set and non-empty (after
   trimming spaces); the first template that applies gives the value. If
   none applies, the attribute is not set.
3. **Scrubbing.** Every value goes through the value scrubber
   (`spec/redaction-vectors.json`, `cases`) before it is recorded, even
   though only non-secret identifiers are mapped.
4. **Types.** Every attribute is a string, including ids and numbers.
5. **Never read:** clone URLs and anything that can carry credentials:
   GitLab `CI_REPOSITORY_URL` (holds the job token), `CI_JOB_TOKEN`,
   Buildkite `BUILDKITE_REPO`, Woodpecker `CI_REPO_CLONE_URL`, and every
   `*_TOKEN`, `*_PASSWORD` or similar variable. Commit messages, author
   names and e-mail addresses are not read either.

## Detection

| Provider | `nospan.ci.provider` | Detected when |
|---|---|---|
| GitHub Actions | `github_actions` | `GITHUB_ACTIONS` = `true` |
| GitLab CI | `gitlab_ci` | `GITLAB_CI` = `true` |
| Woodpecker | `woodpecker` | `CI` = `woodpecker` |
| Buildkite | `buildkite` | `BUILDKITE` = `true` |
| Any other | `generic` | `CI` = `true` or `1` |

A generic CI sets only `nospan.ci.provider`.

## GitHub Actions

| Attribute | Value |
|---|---|
| `cicd.pipeline.name` | `${GITHUB_WORKFLOW}` |
| `cicd.pipeline.run.id` | `${GITHUB_RUN_ID}` |
| `cicd.pipeline.run.url.full` | `${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}` |
| `cicd.pipeline.task.name` | `${GITHUB_JOB}` |
| `cicd.worker.name` | `${RUNNER_NAME}` |
| `vcs.provider.name` | `github` |
| `vcs.owner.name` | `${GITHUB_REPOSITORY_OWNER}` |
| `vcs.repository.url.full` | `${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}` |
| `vcs.ref.head.name` | `${GITHUB_HEAD_REF}` else `${GITHUB_REF_NAME}` |
| `vcs.ref.head.type` | `${GITHUB_REF_TYPE}` |
| `vcs.ref.head.revision` | `${GITHUB_SHA}` |

GitHub has no environment variable for the job's run id or for the
repository name alone, so `cicd.pipeline.task.run.id` and
`vcs.repository.name` are not set.

## GitLab CI

| Attribute | Value |
|---|---|
| `cicd.pipeline.name` | `${CI_PIPELINE_NAME}` else `${CI_PROJECT_PATH}` |
| `cicd.pipeline.run.id` | `${CI_PIPELINE_ID}` |
| `cicd.pipeline.run.url.full` | `${CI_PIPELINE_URL}` |
| `cicd.pipeline.task.name` | `${CI_JOB_NAME}` |
| `cicd.pipeline.task.run.id` | `${CI_JOB_ID}` |
| `cicd.pipeline.task.run.url.full` | `${CI_JOB_URL}` |
| `cicd.worker.id` | `${CI_RUNNER_ID}` |
| `cicd.worker.name` | `${CI_RUNNER_DESCRIPTION}` |
| `vcs.provider.name` | `gitlab` |
| `vcs.owner.name` | `${CI_PROJECT_NAMESPACE}` |
| `vcs.repository.name` | `${CI_PROJECT_NAME}` |
| `vcs.repository.url.full` | `${CI_PROJECT_URL}` |
| `vcs.ref.head.name` | `${CI_MERGE_REQUEST_SOURCE_BRANCH_NAME}` else `${CI_COMMIT_REF_NAME}` |
| `vcs.ref.head.revision` | `${CI_COMMIT_SHA}` |
| `vcs.change.id` | `${CI_MERGE_REQUEST_IID}` |

## Woodpecker

| Attribute | Value |
|---|---|
| `cicd.pipeline.name` | `${CI_WORKFLOW_NAME}` |
| `cicd.pipeline.run.id` | `${CI_PIPELINE_NUMBER}` |
| `cicd.pipeline.run.url.full` | `${CI_PIPELINE_URL}` |
| `cicd.pipeline.task.name` | `${CI_STEP_NAME}` |
| `cicd.pipeline.task.run.url.full` | `${CI_STEP_URL}` |
| `vcs.provider.name` | `${CI_FORGE_TYPE}` |
| `vcs.owner.name` | `${CI_REPO_OWNER}` |
| `vcs.repository.name` | `${CI_REPO_NAME}` |
| `vcs.repository.url.full` | `${CI_REPO_URL}` |
| `vcs.ref.head.name` | `${CI_COMMIT_SOURCE_BRANCH}` else `${CI_COMMIT_BRANCH}` |
| `vcs.ref.head.revision` | `${CI_COMMIT_SHA}` |
| `vcs.change.id` | `${CI_COMMIT_PULL_REQUEST}` |

Woodpecker exposes no step id and no agent identity to steps.
`CI_PIPELINE_NUMBER` is unique per repository.

## Buildkite

| Attribute | Value |
|---|---|
| `cicd.pipeline.name` | `${BUILDKITE_PIPELINE_SLUG}` |
| `cicd.pipeline.run.id` | `${BUILDKITE_BUILD_ID}` |
| `cicd.pipeline.run.url.full` | `${BUILDKITE_BUILD_URL}` |
| `cicd.pipeline.task.name` | `${BUILDKITE_LABEL}` else `${BUILDKITE_STEP_KEY}` |
| `cicd.pipeline.task.run.id` | `${BUILDKITE_JOB_ID}` |
| `cicd.pipeline.task.run.url.full` | `${BUILDKITE_BUILD_URL}#${BUILDKITE_JOB_ID}` |
| `cicd.worker.id` | `${BUILDKITE_AGENT_ID}` |
| `cicd.worker.name` | `${BUILDKITE_AGENT_NAME}` |
| `vcs.provider.name` | `${BUILDKITE_PIPELINE_PROVIDER}` |
| `vcs.ref.head.name` | `${BUILDKITE_BRANCH}` |
| `vcs.ref.head.revision` | `${BUILDKITE_COMMIT}` |

`BUILDKITE_PULL_REQUEST` is `false` outside pull requests, so it is not
mapped to `vcs.change.id`.
