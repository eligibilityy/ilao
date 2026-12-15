import { definePlugin } from "@ilao/api";
import { CreateIssue } from "./create.tsx";
import { MyIssues, MyPullRequests } from "./issues.tsx";
import { MyRepositories } from "./repositories.tsx";

export default definePlugin({
  commands: {
    "my-pull-requests": MyPullRequests,
    "my-issues": MyIssues,
    "my-repositories": MyRepositories,
    "create-issue": CreateIssue,
  },
});
