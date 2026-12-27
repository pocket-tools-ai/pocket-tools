import { agentGateway } from "./gateway.ts";
import { settingsFromEnvironment } from "./settings.ts";

Deno.serve(agentGateway(settingsFromEnvironment()));
