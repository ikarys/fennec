# Security

## Reporting a vulnerability

Report it through GitHub's private vulnerability reporting (Security tab > Report a vulnerability), not in a public
issue. The report stays private, and the maintainer acknowledges it within 7 days. Only the latest release and
`develop` are supported. The first Fennec (0.11 and before, branch `legacy`) is not maintained any more.

## Who is trusted

1. **The user** is, and is never blocked.
2. **Fennec itself** is: the program that keeps the copies, writes in the folder of the user and answers the page.
3. **What a model writes is not**: commands, files, pages, and the requests it was tricked into by a file or a web page
   it read. It runs in the sandbox. The sandbox is the wall, the instructions given to the model are not.

## What is protected

| Claim | How | Tests |
|---|---|---|
| The folder of the user does not change before they accept. | The agent works on a copy. A file the user changed meanwhile is a conflict, and nothing is written through a link that leaves the folder. | `server/src/review/accept.rs::a_file_the_user_changed_or_removed_meanwhile_is_a_conflict`, `::nothing_is_written_through_a_link_out_of_the_folder` |
| Only the folders of the user can be picked: in their home, and on the disks of Windows under WSL. | Each path is followed to where it really leads, links and `..` included, before it is looked at, opened, or a folder is made there. A disk is `/mnt/` and one letter, mounted from Windows. Nothing else of the machine is reached, and no folder is made over something. | `server/src/workspace/folders.rs::nothing_else_of_the_machine_is_reached`, `::a_name_that_is_not_one_makes_nothing`, `::a_folder_never_takes_the_place_of_something`, `server/src/workspace/places.rs::only_the_disks_of_windows_are_found_in_the_mounts` |
| Files whose name looks like a secret are not shown to the agent. | They are left out of the copy, by name. | `server/src/workspace/names.rs::secrets_and_heavy_folders_are_left_out` |
| Nothing goes from one session to the next without the user. | The agent can only propose a fact, shown whole under its answer without what would be invisible in it. Only the page keeps it. The sheets are read-only in the sandbox, and who judges a work is told nothing of them. | `server/src/tests/memory.rs::nothing_is_kept_before_the_user_says_so_and_then_the_next_session_knows`, `::earlier_sessions_are_read_by_a_new_one_which_only_proposes`, `core/src/memory.rs::what_does_not_show_is_not_kept` |
| An agent that only reads changes nothing, whatever its model does. | It works on a copy that is dropped after its answer. The tools that act on the world are refused to it, and a command on the machine is always asked. Only the pictures of `.fennec/` are kept: regular files, never through a link. | `server/src/tests/hosts.rs::one_who_reads_changes_nothing_shows_its_pictures_and_signs`, `::what_acts_on_the_world_is_refused_to_one_who_reads_and_a_command_is_always_asked`, `server/src/engine/sandbox.rs::the_pictures_of_a_copy_are_kept_and_no_link_leads_out_of_it` |
| The agent does not see the home of the user. | `bwrap` shows it the system read-only, its copy, its own memory, the facts the user kept, and the skills that are switched on. | `server/src/engine/sandbox.rs::the_home_of_the_user_is_never_shown` |
| Nothing it starts outlives its turn. | The sandbox has its own processes, which end with it. | `server/src/engine/sandbox.rs::what_is_left_running_ends_with_the_program` |
| Nothing it wrote runs outside of the sandbox before the user read it. | An automatic commit is refused in a repository that has hooks. | `server/src/tests/commit.rs::nothing_the_agent_wrote_runs_outside_the_sandbox_before_the_user_read_it` |
| A command leaves the sandbox only when the user allows it. | The exact command is shown. It can be allowed until the session ends only when it uses no file the agent can change, and one that hides something is refused. The same programs can be allowed, whatever their arguments, when no argument can hide a program; every command can be allowed for the session, a password excepted. | `server/src/tests/machine.rs::a_refusal_a_stop_and_a_command_that_hides_something_run_nothing`, `::the_same_command_is_allowed_for_the_session_only_when_the_agent_cannot_change_it`, `::the_same_programs_run_again_with_other_arguments_until_the_user_takes_it_back`, `::every_command_runs_without_asking_for_the_session_except_a_password` |
| What a model wrote never runs because it starts with `!`. | Only a message marked as typed in the line runs. A ready answer is not marked, and a next step that starts with `!` is not offered to the line. | `server/src/tests/runs.rs::a_text_that_was_not_typed_never_runs`, `core/src/ran.rs::no_blank_hides_a_command_that_is_offered` |
| Without a word for each one, a command can only read, and change the folder of the session. | Once the user chose it for a session, commands run behind a fence (`bwrap`): the system and the home are read-only, files whose name looks like a secret and what starts with a dot in the home are hidden, there is no network, service, socket nor process of the machine. All else is asked. A folder too large to be looked through is not shown. | `server/src/machine/fence.rs::it_reads_the_home_and_only_writes_in_the_folder`, `::a_secret_is_not_there_to_be_read`, `::no_service_and_no_network_is_reached`, `server/src/tests/machine.rs::once_allowed_what_is_without_risk_runs_without_asking_until_the_user_takes_it_back` |
| Such a command leaves nothing that runs by itself. | Repositories, hooks, and the settings of editors and agents are read-only. New ones are renamed `.held`. | `server/src/machine/fence.rs::what_runs_by_itself_stays_as_it_was_and_a_new_one_is_put_aside` |
| A server starts on the machine only when the user says so, each time the agent asks. | Its name and whole command are shown, and it can be allowed neither for the session nor behind the fence. It never starts from the copy of the agent. What is found in the files of a project is offered by names written in our code, and nothing is run to find it. The list is kept out of the repository. | `server/src/tests/servers.rs::an_agent_offers_a_server_that_only_starts_with_a_word_of_the_user_each_time`, `::a_server_is_never_started_from_the_copy_of_an_agent_nor_without_a_folder`, `::a_project_offers_what_its_files_can_start_and_runs_nothing_to_know_it`, `core/src/servers.rs::a_folder_offers_what_it_can_start_and_only_names_written_here` |
| What a server prints cannot lead the user elsewhere. | Its address is only read when it is one of this machine. | `core/src/servers.rs::the_address_is_read_through_the_colours_and_only_when_it_is_this_machine` |
| A password never reaches the agent. | A command that wants one goes to a terminal that only the page can use. | `server/src/tests/machine.rs::a_command_that_wants_a_password_goes_to_the_terminal_and_the_agent_does_not_see_it`, `::a_terminal_is_for_the_page_alone` |
| Another site, or what the agent runs, cannot use the page in place of the user. | The server listens on 127.0.0.1, checks `Host` and `Origin` (DNS rebinding, CSRF) and asks for a key. | `server/src/http/guard.rs::foreign_addresses_and_sites_are_refused`, `server/src/tests/preview.rs::what_the_agent_runs_cannot_use_the_tool` |
| A page the agent made cannot use Fennec. | It has an address of its own, and Fennec cannot be put in a frame. | `server/src/tests/preview.rs::pages_are_served_on_an_address_that_cannot_use_the_api`, `::the_tool_loads_nothing_from_elsewhere_and_a_page_is_not_held_to_it` |
| The agent never sees the key of a model provider. | It is given an address of Fennec that lasts one turn. The key is not shown again in the page. The same goes for a key in headers the user chose, which do not follow a redirection. | `server/src/tests/providers.rs::the_agent_uses_a_model_that_has_a_key_and_never_sees_the_key`, `::the_agent_uses_a_model_that_has_its_key_in_a_header_and_never_sees_it`, `::a_key_is_kept_and_never_shown`, `::a_header_does_not_follow_a_server_that_sends_elsewhere` |
| The login of Claude Code or Codex is not seen by what it runs. | Fennec never reads it. Each command runs in a second sandbox, without the folder of the login nor the processes of the program. For Codex that sandbox is its own, with the limits Fennec gives it, and no turn starts unless it says it took them. What starts it cannot be replaced by the agent. | `server/src/engine/claude/tests.rs::the_commands_of_the_agent_never_see_the_login_nor_the_program`, `::a_command_cannot_take_the_place_of_the_shell_that_starts_the_next_one`, `server/src/engine/codex/tests.rs::its_settings_keep_the_login_from_its_commands_and_the_repository_from_it`, `::nothing_is_asked_of_it_without_its_walls` |
| A repository gives no orders to such an agent. | Its settings, hooks and servers are not loaded. | `server/src/engine/claude/tests.rs::a_repository_cannot_speak_to_it_and_a_turn_without_commands_has_none`, `server/src/engine/codex/tests.rs::its_settings_keep_the_login_from_its_commands_and_the_repository_from_it` |
| Such an agent does not read another session. | It is only shown the sessions of its conversation. | `server/src/engine/claude/tests.rs::another_conversation_is_not_seen` |
| An MCP tool that acts is only lent once ticked. | Tools that say they only read are ticked, the others wait. One that acts is refused while a plan waits for the user. Who judges a work gets none. | `server/src/tests/mcp.rs::a_server_lends_what_only_reads_and_what_is_ticked`, `::the_tools_stay_the_same_and_what_acts_waits_for_the_plan`, `::who_judges_a_work_is_lent_nothing` |

## What is not protected

- **The network is open in the sandbox**, including the services of this machine. The agent could send elsewhere what it
  reads in its copy. Web searches go through Exa, which receives the search terms.
- A command the user allows has all their rights, and nothing takes back what it did.
- Behind the fence, a command can change and delete the files of the folder of the session without asking, and nothing
  takes that back. It can also change what the user runs later, such as a `Makefile` or a script. What it reads in the
  home goes to the agent, whose sandbox has the network.
- Behind the fence, secrets are not looked for in folders a tool made (`node_modules`, `target`…), nor in `/etc`.
- What the user keeps in the memory can be read by the agent of any session, on any project, and goes where its model
  runs: the sheets are not the place for a secret. A fact the user keeps is believed in every session it is told in.
- A secret is recognised by the name of its file. One written in an ordinary file is copied like the rest.
- The keys of the providers and the tokens of the MCP servers are kept in clear in the data folder. The agent cannot
  read them, another program of the user can.
- Claude Code runs in the sandbox with its login, which it needs. Its own tools that read, search and write files are kept
  from it by a rule given to the program, not by a wall of Fennec: a fault in that program could show it to the model.
- Codex runs in the sandbox with its login too. The wall around its commands is made by that program, on the orders of
  Fennec: the tests check the orders, and the wall itself was tried by hand with Codex 0.180.0.
- What is said to such an agent, and the files it reads, go to the company that runs its models.
- An MCP server is believed when it says that a tool only reads.
- A result without a command to prove it is judged by the same model, and can be wrong.
- The user can let files go in their folder without being asked, in a session or in a folder. What other agents obey
  (`AGENTS.md`, `CLAUDE.md`, `SKILL.md`, `.claude/`, `.codex/`) is asked all the same.
- Instructions hidden in a file or a page are contained by the sandbox, not prevented.

## Check it yourself

`just check` runs every test above; the ones of the sandbox need `bwrap`. `just secrets` looks for secrets in the
history. The reports of `audit/` dated before 2026-12-31 are about the first Fennec.
