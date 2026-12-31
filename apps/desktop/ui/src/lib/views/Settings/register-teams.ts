/** A team that shares a register, on a server that can be reached now. */
export interface OfferedTeam {
  backend: string;
  server: string;
  team_id: string;
  name: string;
}
