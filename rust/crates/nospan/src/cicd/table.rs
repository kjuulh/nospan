//! `spec/cicd.md` in detection order, in the same compact form as Go's
//! `cicd_table.go`. `provider` lines give the name, the detection variable
//! and its values; the lines under one give an attribute and its
//! templates, the first whose variables are all set winning. Templates hold
//! no spaces. `tests.rs` checks it against the spec.

pub(super) const TABLE: &str = "provider github_actions GITHUB_ACTIONS true
cicd.pipeline.name ${GITHUB_WORKFLOW}
cicd.pipeline.run.id ${GITHUB_RUN_ID}
cicd.pipeline.run.url.full ${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}
cicd.pipeline.task.name ${GITHUB_JOB}
cicd.worker.name ${RUNNER_NAME}
vcs.provider.name github
vcs.owner.name ${GITHUB_REPOSITORY_OWNER}
vcs.repository.url.full ${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}
vcs.ref.head.name ${GITHUB_HEAD_REF} ${GITHUB_REF_NAME}
vcs.ref.head.type ${GITHUB_REF_TYPE}
vcs.ref.head.revision ${GITHUB_SHA}
provider gitlab_ci GITLAB_CI true
cicd.pipeline.name ${CI_PIPELINE_NAME} ${CI_PROJECT_PATH}
cicd.pipeline.run.id ${CI_PIPELINE_ID}
cicd.pipeline.run.url.full ${CI_PIPELINE_URL}
cicd.pipeline.task.name ${CI_JOB_NAME}
cicd.pipeline.task.run.id ${CI_JOB_ID}
cicd.pipeline.task.run.url.full ${CI_JOB_URL}
cicd.worker.id ${CI_RUNNER_ID}
cicd.worker.name ${CI_RUNNER_DESCRIPTION}
vcs.provider.name gitlab
vcs.owner.name ${CI_PROJECT_NAMESPACE}
vcs.repository.name ${CI_PROJECT_NAME}
vcs.repository.url.full ${CI_PROJECT_URL}
vcs.ref.head.name ${CI_MERGE_REQUEST_SOURCE_BRANCH_NAME} ${CI_COMMIT_REF_NAME}
vcs.ref.head.revision ${CI_COMMIT_SHA}
vcs.change.id ${CI_MERGE_REQUEST_IID}
provider woodpecker CI woodpecker
cicd.pipeline.name ${CI_WORKFLOW_NAME}
cicd.pipeline.run.id ${CI_PIPELINE_NUMBER}
cicd.pipeline.run.url.full ${CI_PIPELINE_URL}
cicd.pipeline.task.name ${CI_STEP_NAME}
cicd.pipeline.task.run.url.full ${CI_STEP_URL}
vcs.provider.name ${CI_FORGE_TYPE}
vcs.owner.name ${CI_REPO_OWNER}
vcs.repository.name ${CI_REPO_NAME}
vcs.repository.url.full ${CI_REPO_URL}
vcs.ref.head.name ${CI_COMMIT_SOURCE_BRANCH} ${CI_COMMIT_BRANCH}
vcs.ref.head.revision ${CI_COMMIT_SHA}
vcs.change.id ${CI_COMMIT_PULL_REQUEST}
provider buildkite BUILDKITE true
cicd.pipeline.name ${BUILDKITE_PIPELINE_SLUG}
cicd.pipeline.run.id ${BUILDKITE_BUILD_ID}
cicd.pipeline.run.url.full ${BUILDKITE_BUILD_URL}
cicd.pipeline.task.name ${BUILDKITE_LABEL} ${BUILDKITE_STEP_KEY}
cicd.pipeline.task.run.id ${BUILDKITE_JOB_ID}
cicd.pipeline.task.run.url.full ${BUILDKITE_BUILD_URL}#${BUILDKITE_JOB_ID}
cicd.worker.id ${BUILDKITE_AGENT_ID}
cicd.worker.name ${BUILDKITE_AGENT_NAME}
vcs.provider.name ${BUILDKITE_PIPELINE_PROVIDER}
vcs.ref.head.name ${BUILDKITE_BRANCH}
vcs.ref.head.revision ${BUILDKITE_COMMIT}
provider generic CI true 1
";
