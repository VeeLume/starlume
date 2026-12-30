// Your ranks stand beside the missions now; old links lead there.
import { redirect } from "@sveltejs/kit";

export function load(): never {
  redirect(307, "/contracts");
}
