// A Vitest environment for tests with Svelte effects: Node, but with Svelte
// built for a browser. Its server build, the usual one here, skips effects.
import { builtinEnvironments, type Environment } from "vitest/runtime";

export default { ...builtinEnvironments.node, name: "svelte-client", viteEnvironment: "client" } satisfies Environment;
