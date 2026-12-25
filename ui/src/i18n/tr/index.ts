// The Turkish dictionary: one object per area, from the files beside this one. ../index makes
// it, or ../en, the live `tr`. Parameterised text is a function.
import { app } from "./app";
import { assistant } from "./assistant";
import { common } from "./common";
import { decoders } from "./decoders";
import { detail } from "./detail";
import { devices } from "./devices";
import { die } from "./die";
import { history } from "./history";
import { job } from "./job";
import { overview } from "./overview";
import { plan } from "./plan";
import { results } from "./results";
import { search } from "./search";
import { settings } from "./settings";
import { status } from "./status";
import { update } from "./update";
import { updates } from "./updates";

export const trMessages = {
  common,
  app,
  search,
  overview,
  settings,
  devices,
  die,
  status,
  detail,
  decoders,
  results,
  plan,
  job,
  history,
  assistant,
  update,
  updates,
} as const;
