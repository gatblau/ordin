//! The catalogue rows, in table order (ServiceApi.md *Command catalogue, version 1.0* and its
//! amendments). Generated once from the spec table and kept by hand: each row is
//! `module verb method => Input => Result, Scope, Effect, Budget;`.
//!
//! The rows every build holds are written once in `catalogue_rows!`; the twenty `minutes` rows
//! (ServiceApi.md SVC-MIN-1) are appended only when the crate is built with its `minutes` switch, so
//! a build without it has no such row in `CATALOGUE`, in the generated trait or in `schema.gen.json`
//! (SVC-MIN-3).

macro_rules! catalogue_rows {
    ($d:tt; $($extra:tt)*) => {
service_catalogue! {
    $d;
    service hello service_hello => ::ordin_service_api::Done => ::ordin_service_api::commands::ServiceHello, Any, Read, Interactive;
    app quit app_quit => ::ordin_service_api::Done => ::ordin_service_api::commands::AppQuitResult, Local, Change, Interactive;
    app pick_folder app_pick_folder => ::ordin_service_api::Done => ::ordin_service_api::commands::AppPickFolderResult, Local, Read, WaitsForPerson;
    app pick_files app_pick_files => ::ordin_service_api::Done => ::ordin_service_api::commands::AppPickFilesResult, Local, Read, WaitsForPerson;
    settings get settings_get => ::ordin_service_api::commands::SettingsSectionRef => ::ordin_service_api::commands::SettingsView, Local, Read, Interactive;
    settings change settings_change => ::ordin_service_api::commands::ChangeSetting => ::ordin_service_api::commands::SettingView, Local, Change, Interactive;
    files save_copy files_save_copy => ::ordin_service_api::commands::SaveCopy => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    files save_export files_save_export => ::ordin_service_api::commands::FilesSaveExportInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    files save_exports files_save_exports => ::ordin_service_api::commands::FilesSaveExportsInput => ::ordin_service_api::commands::SavedExports, Local, Change, WaitsForPerson;
    files save_picture files_save_picture => ::ordin_service_api::commands::FilesSavePictureInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    app open_slack_link app_open_slack_link => ::ordin_service_api::commands::AppOpenSlackLinkInput => ::ordin_service_api::Done, Local, Read, Interactive;
    app open_web_page app_open_web_page => ::ordin_service_api::commands::OpenWebPage => ::ordin_service_api::Done, Local, Change, Interactive;
    app open_link app_open_link => ::ordin_service_api::commands::AppOpenLinkInput => ::ordin_service_api::Done, Local, Change, Interactive;
    app ssh_keys app_ssh_keys => ::ordin_service_api::Done => ::ordin_service_api::commands::SshKeysView, Local, Read, Interactive;
    app create_ssh_key app_create_ssh_key => ::ordin_service_api::Done => ::ordin_service_api::commands::SshKeysView, Local, Change, Interactive;
    app choose_ssh_key app_choose_ssh_key => ::ordin_service_api::commands::ChooseSshKey => ::ordin_service_api::commands::SshKeysView, Local, Change, Interactive;
    app check_ssh_key app_check_ssh_key => ::ordin_service_api::Done => ::ordin_service_api::commands::SshKeyCheck, Local, Read, Interactive;
    app install_place app_install_place => ::ordin_service_api::Done => ::ordin_service_api::commands::InstallPlace, Local, Read, Interactive;
    app move_to_applications app_move_to_applications => ::ordin_service_api::Done => ::ordin_service_api::commands::MovedToApplications, Local, Change, Interactive;
    app memory_models app_memory_models => ::ordin_service_api::Done => ::ordin_service_api::commands::MemoryModelsView, Local, Read, Interactive;
    app download_memory_models app_download_memory_models => ::ordin_service_api::Done => ::ordin_service_api::commands::MemoryModelsView, Local, Change, Interactive;
    app stop_memory_models_download app_stop_memory_models_download => ::ordin_service_api::Done => ::ordin_service_api::commands::MemoryModelsView, Local, Change, Interactive;
    app decline_memory_models app_decline_memory_models => ::ordin_service_api::Done => ::ordin_service_api::commands::MemoryModelsView, Local, Change, Interactive;
    app agent_settings app_agent_settings => ::ordin_service_api::Done => ::ordin_service_api::commands::AgentSettingsView, Local, Read, Interactive;
    app change_agent_setting app_change_agent_setting => ::ordin_service_api::commands::ChangeAgentSetting => ::ordin_service_api::commands::AgentSettingsView, Local, Change, Interactive;
    identity relay_sign_in identity_relay_sign_in => ::ordin_service_api::commands::identity::IdentityRelaySignInInput => ::ordin_service_api::commands::identity::CredentialView, Local, Change, Interactive;
    home view home_view => ::ordin_service_api::commands::home::HomeViewInput => ::ordin_service_api::commands::home::HomeView, Any, Read, Interactive;
    home opened home_opened => ::ordin_service_api::commands::home::HomeOpenedInput => ::ordin_service_api::Done, Any, Change, Interactive;
    home workspace_opened home_workspace_opened => ::ordin_service_api::commands::home::HomeWorkspaceOpenedInput => ::ordin_service_api::Done, Any, Change, Interactive;
    home changed_marks home_changed_marks => ::ordin_service_api::commands::home::HomeChangedMarksInput => Vec<::ordin_service_api::commands::home::ChangedMark>, Any, Read, Interactive;
    home document_opened home_document_opened => ::ordin_service_api::commands::home::HomeDocumentOpenedInput => ::ordin_service_api::Done, Any, Change, Interactive;
    home run_again_inputs home_run_again_inputs => ::ordin_service_api::commands::home::HomeRunAgainInputsInput => Vec<::ordin_service_api::commands::home::RunAgainInput>, Any, Read, Interactive;
    home needs_you home_needs_you => ::ordin_service_api::commands::home::HomeNeedsYouInput => Vec<::ordin_service_api::commands::home::HomeRow>, Any, Read, Interactive;
    search query search_query => ::ordin_service_api::commands::search::SearchQueryInput => ::ordin_service_api::commands::search::SearchAnswer, Any, Read, Search;
    workspaces create workspaces_create => ::ordin_service_api::commands::workspaces::WorkspacesCreateInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces rename workspaces_rename => ::ordin_service_api::commands::workspaces::WorkspacesRenameInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces archive workspaces_archive => ::ordin_service_api::commands::workspaces::WorkspacesArchiveInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces restore workspaces_restore => ::ordin_service_api::commands::workspaces::WorkspacesRestoreInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces bin_impact workspaces_bin_impact => ::ordin_service_api::commands::workspaces::WorkspacesBinImpactInput => ::ordin_service_api::commands::workspaces::BinImpact, Any, Read, Interactive;
    workspaces move_to_bin workspaces_move_to_bin => ::ordin_service_api::commands::workspaces::WorkspacesMoveToBinInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces restore_from_bin workspaces_restore_from_bin => ::ordin_service_api::commands::workspaces::WorkspacesRestoreFromBinInput => ::ordin_service_api::commands::workspaces::Workspace, Any, Change, Interactive;
    workspaces delete_from_bin workspaces_delete_from_bin => ::ordin_service_api::commands::workspaces::WorkspacesDeleteFromBinInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workspaces empty_bin workspaces_empty_bin => ::ordin_service_api::commands::workspaces::WorkspacesEmptyBinInput => ::ordin_service_api::commands::workspaces::WorkspacesEmptyBinResult, Any, Change, Interactive;
    workspaces list workspaces_list => ::ordin_service_api::commands::workspaces::WorkspacesListInput => Vec<::ordin_service_api::commands::workspaces::Workspace>, Any, Read, Interactive;
    workspaces open workspaces_open => ::ordin_service_api::commands::workspaces::WorkspacesOpenInput => ::ordin_service_api::commands::workspaces::OpenReport, Any, Change, Interactive;
    workspaces links workspaces_links => ::ordin_service_api::commands::workspaces::WorkspacesLinksInput => Vec<::ordin_service_api::commands::workspaces::SourceLink>, Any, Read, Interactive;
    workspaces add_link workspaces_add_link => ::ordin_service_api::commands::workspaces::WorkspacesAddLinkInput => ::ordin_service_api::commands::workspaces::SourceLink, Any, Change, Interactive;
    workspaces confirm_link workspaces_confirm_link => ::ordin_service_api::commands::workspaces::WorkspacesConfirmLinkInput => ::ordin_service_api::commands::workspaces::SourceLink, Any, Change, Interactive;
    workspaces decline_link workspaces_decline_link => ::ordin_service_api::commands::workspaces::WorkspacesDeclineLinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workspaces remove_link workspaces_remove_link => ::ordin_service_api::commands::workspaces::WorkspacesRemoveLinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workspaces file_link workspaces_file_link => ::ordin_service_api::commands::workspaces::WorkspacesFileLinkInput => ::ordin_service_api::commands::workspaces::SourceLink, Local, Change, Interactive;
    workspaces create_group workspaces_create_group => ::ordin_service_api::commands::workspaces::WorkspacesCreateGroupInput => ::ordin_service_api::commands::workspaces::GroupEntry, Local, Change, Interactive;
    workspaces groups workspaces_groups => ::ordin_service_api::commands::workspaces::WorkspacesGroupsInput => Vec<::ordin_service_api::commands::workspaces::GroupEntry>, Local, Read, Interactive;
    workspaces rename_group workspaces_rename_group => ::ordin_service_api::commands::workspaces::WorkspacesRenameGroupInput => ::ordin_service_api::commands::workspaces::GroupEntry, Local, Change, Interactive;
    workspaces bin_group workspaces_bin_group => ::ordin_service_api::commands::workspaces::WorkspacesBinGroupInput => ::ordin_service_api::commands::workspaces::GroupBinTicket, Local, Change, Interactive;
    workspaces restore_group workspaces_restore_group => ::ordin_service_api::commands::workspaces::WorkspacesRestoreGroupInput => ::ordin_service_api::commands::workspaces::GroupEntry, Local, Change, Interactive;
    workspaces code_settings workspaces_code_settings => ::ordin_service_api::commands::workspaces::WorkspacesCodeSettingsInput => Vec<::ordin_service_api::commands::workspaces::RepositoryCodeSetting>, Local, Read, Interactive;
    workspaces set_workflow_commit workspaces_set_workflow_commit => ::ordin_service_api::commands::workspaces::WorkspacesSetWorkflowCommitInput => ::ordin_service_api::commands::workspaces::RepositoryCodeSetting, Local, Change, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-AU-1
    workspaces principles workspaces_principles => ::ordin_service_api::commands::workspaces::WorkspacesPrinciplesInput => ::ordin_service_api::commands::workspaces::WorkspacePrinciplesView, Local, Read, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-AU-1
    workspaces set_principles workspaces_set_principles => ::ordin_service_api::commands::workspaces::WorkspacesSetPrinciplesInput => ::ordin_service_api::commands::workspaces::WorkspacePrinciplesView, Local, Change, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-AU-1
    workspaces set_autonomy workspaces_set_autonomy => ::ordin_service_api::commands::workspaces::WorkspacesSetAutonomyInput => ::ordin_service_api::commands::workspaces::WorkspacePrinciplesView, Local, Change, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-FN-1
    workspaces functions workspaces_functions => ::ordin_service_api::commands::workspaces::WorkspacesFunctionsInput => Vec<::ordin_service_api::commands::workspaces::FunctionView>, Local, Read, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-FN-2
    workspaces set_function workspaces_set_function => ::ordin_service_api::commands::workspaces::WorkspacesSetFunctionInput => ::ordin_service_api::commands::workspaces::FunctionView, Local, Change, Interactive;
    workspaces link_progress workspaces_link_progress => ::ordin_service_api::commands::workspaces::WorkspacesLinkProgressInput => ::ordin_service_api::commands::workspaces::LinkProgress, Any, Read, Interactive;
    workspaces set_grant workspaces_set_grant => ::ordin_service_api::commands::workspaces::WorkspacesSetGrantInput => Option<::ordin_service_api::commands::workspaces::FolderGrant>, Any, Change, Interactive;
    workspaces grants workspaces_grants => ::ordin_service_api::commands::workspaces::WorkspacesGrantsInput => Vec<::ordin_service_api::commands::workspaces::FolderGrant>, Any, Read, Interactive;
    workspaces propose_confluence_link workspaces_propose_confluence_link => ::ordin_service_api::commands::workspaces::WorkspacesProposeConfluenceLinkInput => ::ordin_service_api::commands::workspaces::ConfluenceLink, Any, Change, Interactive;
    workspaces pause_confluence_link workspaces_pause_confluence_link => ::ordin_service_api::commands::workspaces::WorkspacesPauseConfluenceLinkInput => ::ordin_service_api::commands::workspaces::ConfluenceLink, Any, Change, Interactive;
    workspaces resume_confluence_link workspaces_resume_confluence_link => ::ordin_service_api::commands::workspaces::WorkspacesResumeConfluenceLinkInput => ::ordin_service_api::commands::workspaces::ConfluenceLink, Any, Change, Interactive;
    workspaces remove_confluence_link workspaces_remove_confluence_link => ::ordin_service_api::commands::workspaces::WorkspacesRemoveConfluenceLinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workspaces working_copy_items workspaces_working_copy_items => ::ordin_service_api::commands::workspaces::WorkspacesWorkingCopyItemsInput => Vec<::ordin_service_api::commands::workspaces::WorkingCopyItem>, Any, Read, Interactive;
    workspaces working_copy_item_at workspaces_working_copy_item_at => ::ordin_service_api::commands::workspaces::WorkspacesWorkingCopyItemAtInput => Option<::ordin_service_api::commands::workspaces::WorkingCopyItem>, Any, Read, Interactive;
    workspaces read_item workspaces_read_item => ::ordin_service_api::commands::workspaces::WorkspacesReadItemInput => ::ordin_service_api::commands::workspaces::WorkingCopyItem, Any, Change, Interactive;
    workspaces confluence_links workspaces_confluence_links => ::ordin_service_api::commands::workspaces::WorkspacesConfluenceLinksInput => Vec<::ordin_service_api::commands::workspaces::ConfluenceLink>, Any, Read, Interactive;
    workspaces confluence_publishing workspaces_confluence_publishing => ::ordin_service_api::commands::workspaces::WorkspacesConfluencePublishingInput => ::ordin_service_api::commands::workspaces::ConfluencePublishing, Any, Read, Interactive;
    workspaces email_links workspaces_email_links => ::ordin_service_api::commands::workspaces::WorkspacesEmailLinksInput => Vec<::ordin_service_api::commands::workspaces::EmailLink>, Any, Read, Interactive;
    workspaces add_email_link workspaces_add_email_link => ::ordin_service_api::commands::workspaces::WorkspacesAddEmailLinkInput => ::ordin_service_api::commands::workspaces::EmailLink, Any, Change, Interactive;
    workspaces remove_email_link workspaces_remove_email_link => ::ordin_service_api::commands::workspaces::WorkspacesRemoveEmailLinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workspaces set_email_grant workspaces_set_email_grant => ::ordin_service_api::commands::workspaces::WorkspacesSetEmailGrantInput => Option<::ordin_service_api::commands::workspaces::EmailGrant>, Any, Change, Interactive;
    workspaces set_telegram_grant workspaces_set_telegram_grant => ::ordin_service_api::commands::workspaces::WorkspacesSetTelegramGrantInput => Option<::ordin_service_api::commands::workspaces::TelegramGrant>, Any, Change, Interactive;
    workspaces telegram_grants workspaces_telegram_grants => ::ordin_service_api::commands::workspaces::WorkspacesTelegramGrantsInput => Vec<::ordin_service_api::commands::workspaces::TelegramGrant>, Any, Read, Interactive;
    workspaces set_slack_grant workspaces_set_slack_grant => ::ordin_service_api::commands::workspaces::WorkspacesSetSlackGrantInput => Option<::ordin_service_api::commands::workspaces::SlackGrant>, Any, Change, Interactive;
    workspaces slack_grants workspaces_slack_grants => ::ordin_service_api::commands::workspaces::WorkspacesSlackGrantsInput => Vec<::ordin_service_api::commands::workspaces::SlackGrant>, Any, Read, Interactive;
    workspaces tree workspaces_tree => ::ordin_service_api::commands::WorkspaceRef => ::ordin_service_api::commands::WorkspaceTree, Any, Read, Interactive;
    files add_place files_add_place => ::ordin_service_api::commands::files::FilesAddPlaceInput => ::ordin_service_api::commands::files::Place, Local, Change, Interactive;
    files rename_place files_rename_place => ::ordin_service_api::commands::files::FilesRenamePlaceInput => ::ordin_service_api::commands::files::Place, Any, Change, Interactive;
    files list_folder files_list_folder => ::ordin_service_api::commands::files::FilesListFolderInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::files::FileEntry>, Any, Read, Interactive;
    files preview files_preview => ::ordin_service_api::commands::files::FilesPreviewInput => ::ordin_service_api::commands::files::Preview, Any, Read, Interactive;
    files versions files_versions => ::ordin_service_api::commands::files::FilesVersionsInput => Vec<::ordin_service_api::commands::files::FileVersion>, Any, Read, Interactive;
    files restore_version files_restore_version => ::ordin_service_api::commands::files::FilesRestoreVersionInput => ::ordin_service_api::commands::files::FileVersion, Any, Change, Interactive;
    files import files_import => ::ordin_service_api::commands::files::FilesImportInput => Vec<::ordin_service_api::commands::files::FileEntry>, Local, Change, Interactive;
    files move_to_bin files_move_to_bin => ::ordin_service_api::commands::files::FilesMoveToBinInput => ::ordin_service_api::commands::files::BinTicket, Any, Change, Interactive;
    files restore_from_bin files_restore_from_bin => ::ordin_service_api::commands::files::FilesRestoreFromBinInput => ::ordin_service_api::commands::files::FileVersion, Any, Change, Interactive;
    files save_edit files_save_edit => ::ordin_service_api::commands::files::FilesSaveEditInput => ::ordin_service_api::commands::files::FileVersion, Any, Change, Interactive;
    files published_copies files_published_copies => ::ordin_service_api::commands::files::FilesPublishedCopiesInput => Vec<::ordin_service_api::commands::files::PublishedCopy>, Any, Read, Interactive;
    files search files_search => ::ordin_service_api::commands::files::FilesSearchInput => ::ordin_service_api::commands::files::SearchResults, Any, Read, Search;
    files read_version files_read_version => ::ordin_service_api::commands::files::FilesReadVersionInput => ::ordin_service_api::commands::files::FilesReadVersionResult, Any, Read, Interactive;
    files download files_download => ::ordin_service_api::commands::files::FilesDownloadInput => ::ordin_service_api::commands::files::FilesDownloadResult, Any, Read, Transfer;
    files move files_move => ::ordin_service_api::commands::files::FilesMoveInput => ::ordin_service_api::commands::files::Moved, Local, Change, Interactive;
    files create_folder files_create_folder => ::ordin_service_api::commands::files::FilesCreateFolderInput => ::ordin_service_api::commands::files::FileEntry, Local, Change, Interactive;
    files create_document files_create_document => ::ordin_service_api::commands::files::FilesCreateDocumentInput => ::ordin_service_api::commands::files::FileEntry, Local, Change, Interactive;
    files rename files_rename => ::ordin_service_api::commands::files::FilesRenameInput => ::ordin_service_api::commands::files::Moved, Local, Change, Interactive;
    files move_folder_to_bin files_move_folder_to_bin => ::ordin_service_api::commands::files::FilesMoveFolderToBinInput => ::ordin_service_api::commands::files::FolderBinTicket, Local, Change, Interactive;
    files restore_folder_from_bin files_restore_folder_from_bin => ::ordin_service_api::commands::files::FilesRestoreFolderFromBinInput => ::ordin_service_api::commands::files::FileEntry, Local, Change, Interactive;
    files show_in_folder files_show_in_folder => ::ordin_service_api::commands::files::FilesShowInFolderInput => ::ordin_service_api::Done, Local, Change, Interactive;
    files run_changes files_run_changes => ::ordin_service_api::commands::files::FilesRunChangesInput => ::ordin_service_api::commands::files::RunChanges, Any, Read, Interactive;
    craft open craft_open => ::ordin_service_api::commands::craft::CraftOpenInput => ::ordin_service_api::commands::craft::OpenOutcome, Local, Change, Interactive;
    craft open_with_system_default craft_open_with_system_default => ::ordin_service_api::commands::craft::CraftOpenWithSystemDefaultInput => ::ordin_service_api::commands::craft::OpenOutcome, Local, Change, Interactive;
    craft installations craft_installations => ::ordin_service_api::commands::craft::CraftInstallationsInput => Vec<::ordin_service_api::commands::craft::CraftInstallation>, Local, Read, Interactive;
    craft conversions craft_conversions => ::ordin_service_api::commands::craft::CraftConversionsInput => ::ordin_service_api::commands::craft::CraftConversionsResult, Local, Read, Interactive;
    push list_pending push_list_pending => ::ordin_service_api::commands::push::PushListPendingInput => Vec<::ordin_service_api::commands::push::PendingPush>, Any, Read, Interactive;
    push choose_version push_choose_version => ::ordin_service_api::commands::push::ChooseVersionInput => ::ordin_service_api::commands::push::PendingPush, Any, Change, Interactive;
    push try_again push_try_again => ::ordin_service_api::commands::push::TryAgainInput => ::ordin_service_api::commands::push::PendingPush, Any, Change, Interactive;
    push publish_copy push_publish_copy => ::ordin_service_api::commands::push::PublishCopyRequest => ::ordin_service_api::commands::push::PublishedCopyId, Any, Change, Interactive;
    push update_copies push_update_copies => ::ordin_service_api::commands::push::PushUpdateCopiesInput => Option<::ordin_service_api::commands::push::ApprovalId>, Any, Change, Interactive;
    push copy_action push_copy_action => ::ordin_service_api::commands::push::CopyActionInput => ::ordin_service_api::commands::push::PublishedCopy, Any, Change, Interactive;
    push send_back push_send_back => ::ordin_service_api::commands::push::PushSendBackInput => ::ordin_service_api::commands::push::PendingPush, Any, Change, Interactive;
    confluence find confluence_find => ::ordin_service_api::commands::confluence::ConfluenceFindInput => Vec<::ordin_service_api::commands::confluence::ConfluenceLocation>, Local, Read, Interactive;
    confluence list confluence_list => ::ordin_service_api::commands::confluence::ConfluenceListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::confluence::RemoteItem>, Local, Read, Interactive;
    confluence ready_to_publish confluence_ready_to_publish => ::ordin_service_api::commands::confluence::ConfluenceReadyToPublishInput => Vec<::ordin_service_api::commands::confluence::ReadyItem>, Local, Read, Interactive;
    confluence publish_checked confluence_publish_checked => ::ordin_service_api::commands::confluence::ConfluencePublishCheckedInput => ::ordin_service_api::commands::confluence::ConfluencePublishCheckedResult, Local, Change, Interactive;
    confluence keep_mine confluence_keep_mine => ::ordin_service_api::commands::confluence::ConfluenceKeepMineInput => ::ordin_service_api::Done, Local, Change, Interactive;
    confluence connect_token confluence_connect_token => ::ordin_service_api::commands::confluence::ConfluenceConnectTokenInput => ::ordin_service_api::commands::confluence::ConfluenceUser, Local, Change, Interactive;
    confluence connect_with_jira confluence_connect_with_jira => ::ordin_service_api::Done => ::ordin_service_api::commands::confluence::ConfluenceUser, Local, Change, Interactive;
    confluence replace_token confluence_replace_token => ::ordin_service_api::commands::confluence::ConfluenceReplaceTokenInput => ::ordin_service_api::commands::confluence::ConfluenceUser, Local, Change, Interactive;
    jira connect_token jira_connect_token => ::ordin_service_api::commands::jira::JiraConnectTokenInput => ::ordin_service_api::commands::jira::JiraUser, Local, Change, Interactive;
    jira find_issues jira_find_issues => ::ordin_service_api::commands::jira::JiraFindIssuesInput => Vec<::ordin_service_api::commands::jira::JiraIssueSummary>, Local, Read, Interactive;
    leanix status leanix_status => ::ordin_service_api::Done => ::ordin_service_api::commands::leanix::LeanixStatus, Local, Read, Interactive;
    leanix connect leanix_connect => ::ordin_service_api::commands::leanix::LeanixConnectInput => ::ordin_service_api::commands::leanix::LeanixWorkspace, Local, Change, WaitsForPerson;
    leanix sign_in_again leanix_sign_in_again => ::ordin_service_api::Done => ::ordin_service_api::commands::leanix::LeanixWorkspace, Local, Change, WaitsForPerson;
    leanix disconnect leanix_disconnect => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
    leanix set_access leanix_set_access => ::ordin_service_api::commands::leanix::LeanixSetAccessInput => ::ordin_service_api::Done, Local, Change, Interactive;
    leanix access leanix_access => ::ordin_service_api::commands::leanix::LeanixAccessInput => Vec<::ordin_service_api::commands::leanix::LeanixGrant>, Local, Read, Interactive;
    leanix changes leanix_changes => ::ordin_service_api::commands::leanix::LeanixChangesInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::leanix::LeanixChangeOut>, Local, Read, Interactive;
    leanix try_again leanix_try_again => ::ordin_service_api::commands::leanix::LeanixTryAgainInput => ::ordin_service_api::commands::leanix::LeanixTryAgainResult, Local, Change, Interactive;
    sharepoint find sharepoint_find => ::ordin_service_api::commands::sharepoint::SharepointFindInput => Vec<::ordin_service_api::commands::sharepoint::SharePointLocation>, Any, Read, Interactive;
    sharepoint list sharepoint_list => ::ordin_service_api::commands::sharepoint::SharepointListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::sharepoint::SharePointItem>, Any, Read, Interactive;
    ordin send_message ordin_send_message => ::ordin_service_api::commands::ordin::OrdinSendMessageInput => ::ordin_service_api::commands::ordin::OrdinSendMessageResult, Any, Change, Interactive;
    ordin answer_block ordin_answer_block => ::ordin_service_api::commands::ordin::OrdinAnswerBlockInput => ::ordin_service_api::commands::ordin::OrdinAnswerBlockResult, Any, Change, Interactive;
    ordin summarise ordin_summarise => ::ordin_service_api::commands::ordin::OrdinSummariseInput => ::ordin_service_api::commands::ordin::OrdinSummariseResult, Any, Change, Interactive;
    ordin start_fresh ordin_start_fresh => ::ordin_service_api::commands::ordin::OrdinStartFreshInput => ::ordin_service_api::commands::ordin::OrdinStartFreshResult, Any, Change, Interactive;
    ordin continue_conversation ordin_continue_conversation => ::ordin_service_api::commands::ordin::OrdinContinueConversationInput => ::ordin_service_api::commands::ordin::OrdinContinueConversationResult, Any, Change, Interactive;
    ordin delete_conversation ordin_delete_conversation => ::ordin_service_api::commands::ordin::OrdinDeleteConversationInput => ::ordin_service_api::Done, Any, Change, Interactive;
    ordin list_conversations ordin_list_conversations => ::ordin_service_api::commands::ordin::OrdinListConversationsInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::ordin::ConversationSummary>, Any, Read, Interactive;
    ordin read_conversation ordin_read_conversation => ::ordin_service_api::commands::ordin::OrdinReadConversationInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::ordin::ConversationMessage>, Any, Read, Interactive;
    ordin ask_about_conversation ordin_ask_about_conversation => ::ordin_service_api::commands::ordin::OrdinAskAboutConversationInput => ::ordin_service_api::commands::ordin::OrdinAskAboutConversationResult, Any, Change, Interactive;
    ordin block ordin_block => ::ordin_service_api::commands::ordin::OrdinBlockInput => ::ordin_service_api::commands::ordin::ConversationBlock, Any, Read, Interactive;
    ordin bring_page_up_to_date ordin_bring_page_up_to_date => ::ordin_service_api::commands::ordin::OrdinBringPageUpToDateInput => ::ordin_service_api::commands::ordin::OrdinBringPageUpToDateResult, Any, Change, Interactive;
    ordin estimate_language_draft ordin_estimate_language_draft => ::ordin_service_api::commands::ordin::OrdinEstimateLanguageDraftInput => ::ordin_service_api::commands::ordin::OrdinEstimateLanguageDraftResult, Any, Read, Interactive;
    ordin draft_language ordin_draft_language => ::ordin_service_api::commands::ordin::OrdinDraftLanguageInput => ::ordin_service_api::commands::ordin::OrdinDraftLanguageResult, Any, Change, Interactive;
    ordin stop_language_draft ordin_stop_language_draft => ::ordin_service_api::commands::ordin::OrdinStopLanguageDraftInput => ::ordin_service_api::Done, Any, Change, Interactive;
    voice get voice_get => ::ordin_service_api::commands::voice::VoiceGetInput => ::ordin_service_api::commands::voice::VoiceSettings, Any, Read, Interactive;
    voice update voice_update => ::ordin_service_api::commands::voice::VoiceUpdateInput => ::ordin_service_api::commands::voice::VoiceSettings, Any, Change, Interactive;
    runs get runs_get => ::ordin_service_api::commands::runs::RunsGetInput => ::ordin_service_api::commands::runs::RunView, Any, Read, Interactive;
    runs list runs_list => ::ordin_service_api::commands::runs::RunsListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::runs::Run>, Any, Read, Interactive;
    runs stop runs_stop => ::ordin_service_api::commands::runs::RunsStopInput => ::ordin_service_api::Done, Any, Change, Interactive;
    runs answer runs_answer => ::ordin_service_api::commands::runs::RunsAnswerInput => ::ordin_service_api::Done, Any, Change, Interactive;
    runs try_again runs_try_again => ::ordin_service_api::commands::runs::RunsTryAgainInput => ::ordin_service_api::commands::runs::RunsTryAgainResult, Any, Change, Interactive;
    runs steer runs_steer => ::ordin_service_api::commands::runs::RunsSteerInput => ::ordin_service_api::commands::runs::SteerOutcome, Local, Change, Interactive;
    runs undo_changes runs_undo_changes => ::ordin_service_api::commands::runs::RunsUndoChangesInput => ::ordin_service_api::commands::runs::RunUndone, Any, Change, Interactive;
    runs start_task runs_start_task => ::ordin_service_api::commands::runs::RunsStartTaskInput => ::ordin_service_api::commands::runs::RunsStartTaskResult, Any, Change, Interactive;
    crews get crews_get => ::ordin_service_api::commands::crews::CrewsGetInput => ::ordin_service_api::commands::crews::CrewsGetResult, Any, Read, Interactive;
    crews stop crews_stop => ::ordin_service_api::commands::crews::CrewsStopInput => ::ordin_service_api::Done, Any, Change, Interactive;
    crews continue crews_continue => ::ordin_service_api::commands::crews::CrewsContinueInput => ::ordin_service_api::Done, Any, Change, Interactive;
    crews start crews_start => ::ordin_service_api::commands::crews::CrewsStartInput => ::ordin_service_api::commands::crews::CrewsStartResult, Any, Change, Interactive;
    crews charter crews_charter => ::ordin_service_api::commands::crews::CrewsCharterInput => ::ordin_service_api::commands::crews::CrewsCharterResult, Any, Read, Interactive;
    crews choose_differently crews_choose_differently => ::ordin_service_api::commands::crews::CrewsChooseDifferentlyInput => ::ordin_service_api::commands::crews::CrewsChooseDifferentlyResult, Local, Change, Interactive;
    crews discard_plan crews_discard_plan => ::ordin_service_api::commands::crews::CrewsDiscardPlanInput => ::ordin_service_api::Done, Any, Change, Interactive;
    dashboards refresh dashboards_refresh => ::ordin_service_api::commands::dashboards::DashboardsRefreshInput => ::ordin_service_api::commands::dashboards::DashboardRefreshStarted, Any, Change, Interactive;
    workflows list workflows_list => ::ordin_service_api::commands::workflows::WorkflowsListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::workflows::WorkflowSummary>, Any, Read, Interactive;
    workflows get workflows_get => ::ordin_service_api::commands::workflows::WorkflowsGetInput => ::ordin_service_api::commands::workflows::WorkflowView, Any, Read, Interactive;
    workflows check workflows_check => ::ordin_service_api::commands::workflows::WorkflowsCheckInput => ::ordin_service_api::commands::workflows::WorkflowCheckReport, Any, Read, Interactive;
    workflows save workflows_save => ::ordin_service_api::commands::workflows::WorkflowsSaveInput => ::ordin_service_api::commands::workflows::WorkflowsSaveResult, Any, Change, Interactive;
    workflows discard_draft workflows_discard_draft => ::ordin_service_api::commands::workflows::WorkflowsDiscardDraftInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workflows restore workflows_restore => ::ordin_service_api::commands::workflows::WorkflowsRestoreInput => ::ordin_service_api::commands::workflows::WorkflowsRestoreResult, Any, Change, Interactive;
    workflows rename workflows_rename => ::ordin_service_api::commands::workflows::WorkflowsRenameInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workflows duplicate workflows_duplicate => ::ordin_service_api::commands::workflows::WorkflowsDuplicateInput => ::ordin_service_api::commands::workflows::WorkflowsDuplicateResult, Any, Change, Interactive;
    workflows remove workflows_remove => ::ordin_service_api::commands::workflows::WorkflowsRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workflows export workflows_export => ::ordin_service_api::commands::workflows::WorkflowsExportInput => ::ordin_service_api::commands::workflows::WorkflowsExportResult, Any, Read, Interactive;
    workflows import workflows_import => ::ordin_service_api::commands::workflows::WorkflowsImportInput => ::ordin_service_api::commands::workflows::WorkflowsImportResult, Any, Change, Interactive;
    workflows list_in_repositories workflows_list_in_repositories => ::ordin_service_api::commands::workflows::WorkflowsListInRepositoriesInput => Vec<::ordin_service_api::commands::workflows::RepositoryWorkflowFile>, Any, Read, Interactive;
    workflows add_from_repository workflows_add_from_repository => ::ordin_service_api::commands::workflows::WorkflowsAddFromRepositoryInput => ::ordin_service_api::commands::workflows::WorkflowsAddFromRepositoryResult, Any, Change, Interactive;
    workflows share workflows_share => ::ordin_service_api::commands::workflows::WorkflowsShareInput => ::ordin_service_api::commands::workflows::WorkflowsShareResult, Any, Change, Interactive;
    workflows send_back workflows_send_back => ::ordin_service_api::commands::workflows::WorkflowsSendBackInput => ::ordin_service_api::commands::workflows::WorkflowsSendBackResult, Any, Change, Interactive;
    workflows use_newer workflows_use_newer => ::ordin_service_api::commands::workflows::WorkflowsUseNewerInput => ::ordin_service_api::commands::workflows::WorkflowsUseNewerResult, Any, Change, Interactive;
    workflows keep_as_own workflows_keep_as_own => ::ordin_service_api::commands::workflows::WorkflowsKeepAsOwnInput => ::ordin_service_api::Done, Any, Change, Interactive;
    workflows run workflows_run => ::ordin_service_api::commands::workflows::WorkflowsRunInput => ::ordin_service_api::commands::workflows::WorkflowsRunResult, Any, Change, Interactive;
    workflows run_facts workflows_run_facts => ::ordin_service_api::commands::workflows::WorkflowsRunFactsInput => ::ordin_service_api::commands::workflows::WorkflowRunFacts, Any, Read, Interactive;
    workflows start workflows_start => ::ordin_service_api::commands::workflows::WorkflowsStartInput => ::ordin_service_api::commands::workflows::WorkflowsStartResult, Any, Change, Interactive;
    approval decide approval_decide => ::ordin_service_api::commands::approval::ApprovalPress => ::ordin_service_api::commands::approval::ApprovalOutcome, Any, Change, Interactive;
    approval list_pending approval_list_pending => ::ordin_service_api::commands::approval::ApprovalListPendingInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::approval::ApprovalRecord>, Any, Read, Interactive;
    approval get approval_get => ::ordin_service_api::commands::approval::ApprovalGetInput => ::ordin_service_api::commands::approval::ApprovalRecord, Any, Read, Interactive;
    journal list_entries journal_list_entries => ::ordin_service_api::commands::journal::JournalListEntriesInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::journal::JournalEntry>, Local, Read, Interactive;
    journal list_external_actions journal_list_external_actions => ::ordin_service_api::commands::journal::JournalListExternalActionsInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::journal::ExternalAction>, Any, Read, Interactive;
    journal mark_arrived journal_mark_arrived => ::ordin_service_api::commands::journal::JournalMarkArrivedInput => ::ordin_service_api::commands::journal::ExternalAction, Any, Change, Interactive;
    artefacts list artefacts_list => ::ordin_service_api::commands::artefacts::ArtefactsListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::artefacts::Artefact>, Any, Read, Interactive;
    artefacts get artefacts_get => ::ordin_service_api::commands::artefacts::ArtefactsGetInput => ::ordin_service_api::commands::artefacts::ArtefactsGetResult, Any, Read, Interactive;
    artefacts versions artefacts_versions => ::ordin_service_api::commands::artefacts::ArtefactsVersionsInput => ::ordin_service_api::commands::artefacts::ArtefactsVersionsResult, Any, Read, Interactive;
    reports get reports_get => ::ordin_service_api::commands::reports::ReportsGetInput => ::ordin_service_api::commands::reports::Report, Any, Read, Interactive;
    reports list reports_list => ::ordin_service_api::commands::reports::ReportsListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::reports::ReportSummary>, Any, Read, Interactive;
    dashboards list dashboards_list => ::ordin_service_api::commands::dashboards::DashboardsListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::dashboards::Dashboard>, Any, Read, Interactive;
    dashboards keep dashboards_keep => ::ordin_service_api::commands::dashboards::NewDashboard => ::ordin_service_api::commands::dashboards::Dashboard, Any, Change, Interactive;
    dashboards newest_report dashboards_newest_report => ::ordin_service_api::commands::dashboards::DashboardsNewestReportInput => ::ordin_service_api::commands::dashboards::DashboardNewestReport, Any, Read, Interactive;
    dashboards remove dashboards_remove => ::ordin_service_api::commands::dashboards::DashboardsRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    dashboards export dashboards_export => ::ordin_service_api::commands::dashboards::DashboardsExportInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    dashboards add_to_presentation dashboards_add_to_presentation => ::ordin_service_api::commands::dashboards::DashboardsAddToPresentationInput => ::ordin_service_api::commands::dashboards::PresentationUpdated, Local, Change, WaitsForPerson;
    plans get plans_get => ::ordin_service_api::commands::plans::PlansGetInput => ::ordin_service_api::commands::plans::PlansGetResult, Any, Read, Interactive;
    history get history_get => ::ordin_service_api::commands::history::HistoryGetInput => ::ordin_service_api::commands::history::RetentionSetting, Local, Read, Interactive;
    history set_days history_set_days => ::ordin_service_api::commands::history::HistorySetDaysInput => ::ordin_service_api::commands::history::RetentionSetting, Local, Change, Interactive;
    journal run_external_actions journal_run_external_actions => ::ordin_service_api::commands::journal::JournalRunExternalActionsInput => ::ordin_service_api::commands::journal::JournalRunExternalActionsResult, Any, Read, Interactive;
    diagnostics lines diagnostics_lines => ::ordin_service_api::ordin_types::PageRequest => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::DiagnosticLine>, Local, Read, Interactive;
    diagnostics support_export diagnostics_support_export => ::ordin_service_api::commands::SupportExport => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    diagnostics clear_logs diagnostics_clear_logs => ::ordin_service_api::Done => ::ordin_service_api::commands::LogsCleared, Local, Change, Interactive;
    hosted decide_card hosted_decide_card => ::ordin_service_api::commands::hosted::HostedDecideCardInput => ::ordin_service_api::commands::hosted::HostedDecideCardResult, Local, Change, Interactive;
    profile status profile_status => ::ordin_service_api::commands::profile::ProfileStatusInput => ::ordin_service_api::commands::profile::ProfileStatus, Local, Read, Interactive;
    profile refresh profile_refresh => ::ordin_service_api::commands::profile::ProfileRefreshInput => ::ordin_service_api::commands::profile::RefreshOutcome, Local, Change, Interactive;
    profile get_document profile_get_document => ::ordin_service_api::commands::profile::ProfileGetDocumentInput => ::ordin_service_api::commands::profile::ProfileGetDocumentResult, Local, Read, Interactive;
    remote_agents list remote_agents_list => ::ordin_service_api::commands::remote_agents::RemoteAgentsListInput => ::ordin_service_api::commands::remote_agents::RemoteAgentsListResult, Any, Read, Interactive;
    knowledge list knowledge_list => ::ordin_service_api::commands::knowledge::KnowledgeListInput => ::ordin_service_api::commands::knowledge::PageListing, Any, Read, Interactive;
    knowledge get knowledge_get => ::ordin_service_api::commands::knowledge::KnowledgeGetInput => ::ordin_service_api::commands::knowledge::PageView, Any, Read, Interactive;
    knowledge read_agent_page knowledge_read_agent_page => ::ordin_service_api::commands::knowledge::KnowledgeReadAgentPageInput => ::ordin_service_api::commands::knowledge::KnowledgeReadAgentPageResult, Any, Read, Interactive;
    knowledge save_edit knowledge_save_edit => ::ordin_service_api::commands::knowledge::KnowledgeSaveEditInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge write knowledge_write => ::ordin_service_api::commands::knowledge::KnowledgeWriteInput => ::ordin_service_api::commands::knowledge::KnowledgeWriteResult, Any, Change, Interactive;
    knowledge use_update knowledge_use_update => ::ordin_service_api::commands::knowledge::KnowledgeUseUpdateInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge keep_page knowledge_keep_page => ::ordin_service_api::commands::knowledge::KnowledgeKeepPageInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge leave_it knowledge_leave_it => ::ordin_service_api::commands::knowledge::KnowledgeLeaveItInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge remove knowledge_remove => ::ordin_service_api::commands::knowledge::KnowledgeRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge undo_remove knowledge_undo_remove => ::ordin_service_api::commands::knowledge::KnowledgeUndoRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge copy_to_workspace knowledge_copy_to_workspace => ::ordin_service_api::commands::knowledge::KnowledgeCopyToWorkspaceInput => ::ordin_service_api::commands::knowledge::KnowledgeCopyToWorkspaceResult, Any, Change, Interactive;
    knowledge publish_to_confluence knowledge_publish_to_confluence => ::ordin_service_api::commands::knowledge::KnowledgePublishToConfluenceInput => ::ordin_service_api::commands::knowledge::KnowledgePublishToConfluenceResult, Any, Change, Interactive;
    knowledge accept_suggestion knowledge_accept_suggestion => ::ordin_service_api::commands::knowledge::KnowledgeAcceptSuggestionInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge dismiss_suggestion knowledge_dismiss_suggestion => ::ordin_service_api::commands::knowledge::KnowledgeDismissSuggestionInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge export knowledge_export => ::ordin_service_api::commands::knowledge::KnowledgeExportInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    memory list memory_list => ::ordin_service_api::commands::memory::MemoryListInput => ::ordin_service_api::commands::memory::FactPage, Any, Read, Interactive;
    memory get memory_get => ::ordin_service_api::commands::memory::MemoryGetInput => ::ordin_service_api::commands::memory::MemoryGetResult, Any, Read, Interactive;
    memory correct memory_correct => ::ordin_service_api::commands::memory::MemoryCorrectInput => ::ordin_service_api::commands::memory::FactView, Any, Change, Interactive;
    memory forget memory_forget => ::ordin_service_api::commands::memory::MemoryForgetInput => ::ordin_service_api::commands::memory::ForgetReceipt, Any, Change, Interactive;
    memory remember_everywhere memory_remember_everywhere => ::ordin_service_api::commands::memory::MemoryRememberEverywhereInput => ::ordin_service_api::commands::memory::FactView, Any, Change, Interactive;
    memory keep_checked memory_keep_checked => ::ordin_service_api::commands::memory::MemoryKeepCheckedInput => ::ordin_service_api::commands::memory::FactView, Any, Change, Interactive;
    memory held_writes memory_held_writes => ::ordin_service_api::commands::memory::MemoryHeldWritesInput => Vec<::ordin_service_api::commands::memory::HeldWrite>, Any, Read, Interactive;
    memory keep_held memory_keep_held => ::ordin_service_api::commands::memory::MemoryKeepHeldInput => ::ordin_service_api::Done, Any, Change, Interactive;
    memory discard_held memory_discard_held => ::ordin_service_api::commands::memory::MemoryDiscardHeldInput => ::ordin_service_api::Done, Any, Change, Interactive;
    memory citations_to_confirm memory_citations_to_confirm => ::ordin_service_api::commands::memory::MemoryCitationsToConfirmInput => Vec<::ordin_service_api::ordin_types::MemoryFactId>, Any, Read, Interactive;
    memory confirm_citation memory_confirm_citation => ::ordin_service_api::commands::memory::MemoryConfirmCitationInput => ::ordin_service_api::Done, Any, Change, Interactive;
    mail list_messages mail_list_messages => ::ordin_service_api::commands::mail::ListMessages => ::ordin_service_api::commands::mail::MessagePage, Any, Read, Interactive;
    mail open_message mail_open_message => ::ordin_service_api::commands::mail::OpenMessage => ::ordin_service_api::commands::mail::MessageView, Any, Read, Interactive;
    mail save_attachment mail_save_attachment => ::ordin_service_api::commands::mail::SaveAttachment => ::ordin_service_api::commands::mail::SavedAttachment, Any, Change, Interactive;
    mail get_draft mail_get_draft => ::ordin_service_api::commands::mail::MailGetDraftInput => ::ordin_service_api::commands::mail::EmailDraft, Any, Read, Interactive;
    mail list_drafts mail_list_drafts => ::ordin_service_api::commands::mail::MailListDraftsInput => Vec<::ordin_service_api::commands::mail::EmailDraft>, Any, Read, Interactive;
    mail edit_draft mail_edit_draft => ::ordin_service_api::commands::mail::EditDraft => ::ordin_service_api::commands::mail::EmailDraft, Any, Change, Interactive;
    mail send mail_send => ::ordin_service_api::commands::mail::MailSendInput => ::ordin_service_api::commands::mail::ApprovalId, Any, Change, Interactive;
    mail mark_as_sent mail_mark_as_sent => ::ordin_service_api::commands::mail::MailMarkAsSentInput => ::ordin_service_api::commands::mail::EmailDraft, Any, Change, Interactive;
    mail save_to_mail_drafts mail_save_to_mail_drafts => ::ordin_service_api::commands::mail::MailSaveToMailDraftsInput => ::ordin_service_api::Done, Any, Change, Interactive;
    mail save_in_sent mail_save_in_sent => ::ordin_service_api::commands::mail::MailSaveInSentInput => ::ordin_service_api::commands::mail::SentEmail, Any, Change, Interactive;
    mail discard_draft mail_discard_draft => ::ordin_service_api::commands::mail::MailDiscardDraftInput => ::ordin_service_api::Done, Any, Change, Interactive;
    mail grant mail_grant => ::ordin_service_api::commands::mail::GrantEmail => ::ordin_service_api::commands::mail::EmailGrant, Any, Change, Interactive;
    mail check mail_check => ::ordin_service_api::commands::mail::MailCheckInput => Vec<::ordin_service_api::commands::mail::LinkCheckState>, Any, Change, Interactive;
    mail link_states mail_link_states => ::ordin_service_api::commands::mail::MailLinkStatesInput => Vec<::ordin_service_api::commands::mail::LinkCheckState>, Any, Read, Interactive;
    mail mark_looked mail_mark_looked => ::ordin_service_api::commands::mail::MailMarkLookedInput => ::ordin_service_api::Done, Any, Change, Interactive;
    mail settings mail_settings => ::ordin_service_api::commands::mail::MailSettingsInput => ::ordin_service_api::commands::mail::MailSettings, Any, Read, Interactive;
    mail set_settings mail_set_settings => ::ordin_service_api::commands::mail::MailSettingsUpdate => ::ordin_service_api::commands::mail::MailSettings, Any, Change, Interactive;
    mail verify_sign_in mail_verify_sign_in => ::ordin_service_api::commands::mail::MailVerifySignInInput => ::ordin_service_api::commands::mail::SignInCheck, Any, Read, Interactive;
    telegram status telegram_status => ::ordin_service_api::commands::telegram::TelegramStatusInput => ::ordin_service_api::commands::telegram::TelegramStatus, Any, Read, Interactive;
    telegram connect_bot telegram_connect_bot => ::ordin_service_api::commands::telegram::TelegramConnectBotInput => ::ordin_service_api::commands::telegram::BotInfo, Any, Change, Interactive;
    telegram remove telegram_remove => ::ordin_service_api::commands::telegram::TelegramRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    telegram offered_chats telegram_offered_chats => ::ordin_service_api::commands::telegram::TelegramOfferedChatsInput => Vec<::ordin_service_api::commands::telegram::OfferedChat>, Any, Read, Interactive;
    telegram link telegram_link => ::ordin_service_api::commands::telegram::TelegramLinkInput => ::ordin_service_api::commands::telegram::TelegramLink, Any, Change, Interactive;
    telegram unlink telegram_unlink => ::ordin_service_api::commands::telegram::TelegramUnlinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    telegram links telegram_links => ::ordin_service_api::commands::telegram::TelegramLinksInput => Vec<::ordin_service_api::commands::telegram::LinkSummary>, Any, Read, Interactive;
    telegram messages telegram_messages => ::ordin_service_api::commands::telegram::TelegramMessagesInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::telegram::TelegramMessageOut>, Any, Change, Interactive;
    telegram save_file telegram_save_file => ::ordin_service_api::commands::telegram::TelegramSaveFileInput => ::ordin_service_api::commands::telegram::SavedFile, Any, Change, Interactive;
    telegram try_again telegram_try_again => ::ordin_service_api::commands::telegram::TelegramTryAgainInput => ::ordin_service_api::commands::telegram::ApprovalId, Any, Change, Interactive;
    slack status slack_status => ::ordin_service_api::commands::slack::SlackStatusInput => ::ordin_service_api::commands::slack::SlackStatus, Any, Read, Interactive;
    slack sign_in slack_sign_in => ::ordin_service_api::commands::slack::SlackSignInInput => ::ordin_service_api::commands::slack::SignInChallenge, Any, Change, Interactive;
    slack connect_own_app slack_connect_own_app => ::ordin_service_api::commands::slack::SlackConnectOwnAppInput => ::ordin_service_api::commands::slack::SlackStatus, Any, Change, Interactive;
    slack offered_channels slack_offered_channels => ::ordin_service_api::commands::slack::SlackOfferedChannelsInput => Vec<::ordin_service_api::commands::slack::OfferedSlackChannel>, Any, Read, Interactive;
    slack link slack_link => ::ordin_service_api::commands::slack::SlackLinkInput => ::ordin_service_api::commands::slack::SlackLink, Any, Change, Interactive;
    slack unlink slack_unlink => ::ordin_service_api::commands::slack::SlackUnlinkInput => ::ordin_service_api::Done, Any, Change, Interactive;
    slack links slack_links => ::ordin_service_api::commands::slack::SlackLinksInput => Vec<::ordin_service_api::commands::slack::SlackLinkSummary>, Any, Read, Interactive;
    slack messages slack_messages => ::ordin_service_api::commands::slack::SlackMessagesInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::slack::SlackMessageOut>, Any, Change, Interactive;
    slack set_ordin_reads slack_set_ordin_reads => ::ordin_service_api::commands::slack::SlackSetOrdinReadsInput => ::ordin_service_api::commands::slack::SlackLink, Any, Change, Interactive;
    slack rules slack_rules => ::ordin_service_api::commands::slack::SlackRulesInput => Vec<::ordin_service_api::commands::slack::SlackRuleView>, Any, Read, Interactive;
    slack add_rule slack_add_rule => ::ordin_service_api::commands::slack::SlackAddRuleInput => ::ordin_service_api::commands::slack::SlackRule, Any, Change, Interactive;
    slack turn_off_rule slack_turn_off_rule => ::ordin_service_api::commands::slack::SlackTurnOffRuleInput => ::ordin_service_api::commands::slack::SlackRule, Any, Change, Interactive;
    slack try_again slack_try_again => ::ordin_service_api::commands::slack::SlackTryAgainInput => ::ordin_service_api::commands::slack::ApprovalId, Any, Change, Interactive;
    slack post_record slack_post_record => ::ordin_service_api::commands::slack::SlackPostRecordInput => ::ordin_service_api::commands::slack::SlackPost, Any, Read, Interactive;
    team_knowledge status team_knowledge_status => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatusInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Read, Interactive;
    team_knowledge candidate_links team_knowledge_candidate_links => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeCandidateLinksInput => Vec<::ordin_service_api::commands::team_knowledge::SourceLink>, Any, Read, Interactive;
    team_knowledge turn_on team_knowledge_turn_on => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeTurnOnInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    team_knowledge turn_off team_knowledge_turn_off => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeTurnOffInput => ::ordin_service_api::Done, Any, Change, Interactive;
    team_knowledge check_now team_knowledge_check_now => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeCheckNowInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Read, Interactive;
    team_knowledge get team_knowledge_get => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeGetInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    team_knowledge share team_knowledge_share => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeShareInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    catalogue list_repositories catalogue_list_repositories => ::ordin_service_api::commands::catalogue::CatalogueListRepositoriesInput => Vec<::ordin_service_api::commands::catalogue::RepositorySummary>, Any, Read, Interactive;
    catalogue probe_repository catalogue_probe_repository => ::ordin_service_api::commands::catalogue::ProbeRepositoryInput => ::ordin_service_api::commands::catalogue::RepositoryProbe, Any, Change, Interactive;
    catalogue add_repository catalogue_add_repository => ::ordin_service_api::commands::catalogue::AddRepositoryInput => ::ordin_service_api::commands::catalogue::AgentRepository, Any, Change, Interactive;
    catalogue rename_repository catalogue_rename_repository => ::ordin_service_api::commands::catalogue::RenameRepositoryInput => ::ordin_service_api::commands::catalogue::AgentRepository, Any, Change, Interactive;
    catalogue remove_repository catalogue_remove_repository => ::ordin_service_api::commands::catalogue::CatalogueRemoveRepositoryInput => ::ordin_service_api::Done, Any, Change, Interactive;
    catalogue fetch_now catalogue_fetch_now => ::ordin_service_api::commands::catalogue::CatalogueFetchNowInput => Vec<::ordin_service_api::commands::catalogue::FetchOutcome>, Any, Change, Interactive;
    catalogue search catalogue_search => ::ordin_service_api::commands::catalogue::LibraryQuery => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::catalogue::LibraryEntry>, Any, Read, Search;
    catalogue facets catalogue_facets => ::ordin_service_api::commands::catalogue::LibraryQuery => ::ordin_service_api::commands::catalogue::LibraryFacets, Any, Read, Search;
    catalogue part catalogue_part => ::ordin_service_api::commands::catalogue::CataloguePartInput => ::ordin_service_api::commands::catalogue::PartView, Any, Read, Interactive;
    catalogue read_part catalogue_read_part => ::ordin_service_api::commands::catalogue::CatalogueReadPartInput => ::ordin_service_api::commands::catalogue::PartDocument, Any, Read, Interactive;
    catalogue used_by catalogue_used_by => ::ordin_service_api::commands::catalogue::CatalogueUsedByInput => ::ordin_service_api::commands::catalogue::UsedBy, Any, Read, Interactive;
    catalogue made_of catalogue_made_of => ::ordin_service_api::commands::catalogue::CatalogueMadeOfInput => ::ordin_service_api::commands::catalogue::MadeOf, Any, Read, Interactive;
    catalogue part_history catalogue_part_history => ::ordin_service_api::commands::catalogue::CataloguePartHistoryInput => ::ordin_service_api::commands::catalogue::PartHistory, Any, Read, Interactive;
    catalogue health catalogue_health => ::ordin_service_api::commands::catalogue::CatalogueHealthInput => ::ordin_service_api::commands::catalogue::HealthReport, Any, Read, Interactive;
    catalogue withdrawn_list catalogue_withdrawn_list => ::ordin_service_api::commands::catalogue::CatalogueWithdrawnListInput => Vec<::ordin_service_api::commands::catalogue::WithdrawnListEntry>, Any, Read, Interactive;
    catalogue vocabulary catalogue_vocabulary => ::ordin_service_api::commands::catalogue::CatalogueVocabularyInput => Vec<::ordin_service_api::commands::catalogue::VocabularyTerm>, Any, Read, Interactive;
    catalogue layout catalogue_layout => ::ordin_service_api::commands::catalogue::CatalogueLayoutInput => ::ordin_service_api::commands::catalogue::RepositoryLayout, Any, Read, Interactive;
    catalogue lifecycles catalogue_lifecycles => ::ordin_service_api::commands::catalogue::CatalogueLifecyclesInput => Vec<::ordin_service_api::commands::catalogue::Lifecycle>, Any, Read, Interactive;
    catalogue lifecycle catalogue_lifecycle => ::ordin_service_api::commands::catalogue::CatalogueLifecycleInput => ::ordin_service_api::commands::catalogue::Lifecycle, Any, Read, Interactive;
    checker check_installed checker_check_installed => ::ordin_service_api::commands::checker::CheckInstalledInput => ::ordin_service_api::commands::checker::CheckReport, Any, Change, Interactive;
    checker check_library_item checker_check_library_item => ::ordin_service_api::commands::checker::CheckLibraryItemInput => ::ordin_service_api::commands::checker::CheckReport, Any, Change, Interactive;
    checker report checker_report => ::ordin_service_api::commands::checker::CheckRunRef => ::ordin_service_api::commands::checker::CheckReport, Any, Read, Interactive;
    agents preview_add agents_preview_add => ::ordin_service_api::commands::agents::AddAgentInput => ::ordin_service_api::commands::agents::AddPreview, Any, Read, Interactive;
    agents add agents_add => ::ordin_service_api::commands::agents::AddAgentInput => ::ordin_service_api::commands::agents::AddOutcome, Any, Change, Interactive;
    agents list agents_list => ::ordin_service_api::commands::agents::AgentsListInput => Vec<::ordin_service_api::commands::agents::InstalledAgent>, Any, Read, Interactive;
    agents get agents_get => ::ordin_service_api::commands::agents::AgentsGetInput => ::ordin_service_api::commands::agents::InstalledAgent, Any, Read, Interactive;
    agents change_choice agents_change_choice => ::ordin_service_api::commands::agents::ChangeChoiceInput => ::ordin_service_api::commands::agents::InstalledAgent, Any, Change, Interactive;
    agents accept_update agents_accept_update => ::ordin_service_api::commands::agents::AgentsAcceptUpdateInput => ::ordin_service_api::commands::agents::InstalledAgent, Any, Change, Interactive;
    agents decline_update agents_decline_update => ::ordin_service_api::commands::agents::AgentsDeclineUpdateInput => ::ordin_service_api::commands::agents::InstalledAgent, Any, Change, Interactive;
    agents remove agents_remove => ::ordin_service_api::commands::agents::RemoveAgentInput => ::ordin_service_api::Done, Any, Change, Interactive;
    agents made_of agents_made_of => ::ordin_service_api::commands::agents::MadeOfInput => ::ordin_service_api::commands::agents::InstalledMadeOf, Any, Read, Interactive;
    agents installed_files agents_installed_files => ::ordin_service_api::commands::agents::InstalledFilesInput => Vec<::ordin_service_api::commands::agents::InstalledFileEntry>, Any, Read, Interactive;
    agents installed_file agents_installed_file => ::ordin_service_api::commands::agents::InstalledFileInput => ::ordin_service_api::commands::agents::InstalledFileText, Any, Read, Interactive;
    agents part_page agents_part_page => ::ordin_service_api::commands::agents::PartPageInput => ::ordin_service_api::commands::agents::PartPage, Any, Read, Interactive;
    authoring make_agent authoring_make_agent => ::ordin_service_api::commands::authoring::MakeAgentInput => ::ordin_service_api::commands::authoring::AgentDraftView, Any, Change, Interactive;
    authoring make_this_agent authoring_make_this_agent => ::ordin_service_api::commands::authoring::AgentDraftId => ::ordin_service_api::commands::authoring::AgentDraftView, Any, Change, Interactive;
    authoring update_agent_draft authoring_update_agent_draft => ::ordin_service_api::commands::authoring::UpdateAgentDraftInput => ::ordin_service_api::commands::authoring::AgentDraftView, Any, Change, Interactive;
    authoring rehearse authoring_rehearse => ::ordin_service_api::commands::authoring::RehearseInput => ::ordin_service_api::commands::authoring::Rehearsal, Any, Change, Interactive;
    authoring try_it authoring_try_it => ::ordin_service_api::commands::authoring::TryItInput => ::ordin_service_api::commands::authoring::AgentInstanceId, Any, Change, Interactive;
    authoring set_publish_to authoring_set_publish_to => ::ordin_service_api::commands::authoring::SetPublishToInput => ::ordin_service_api::commands::authoring::AgentDraftView, Any, Change, Interactive;
    authoring new_part authoring_new_part => ::ordin_service_api::commands::authoring::NewPartInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring change_part authoring_change_part => ::ordin_service_api::commands::authoring::ChangePartInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring stop_using_in_new_agents authoring_stop_using_in_new_agents => ::ordin_service_api::commands::authoring::PartId => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring withdraw authoring_withdraw => ::ordin_service_api::commands::authoring::WithdrawInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring vocabulary_change authoring_vocabulary_change => ::ordin_service_api::commands::authoring::VocabularyChangeInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring update_part_draft authoring_update_part_draft => ::ordin_service_api::commands::authoring::UpdatePartDraftInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring suggest_wording authoring_suggest_wording => ::ordin_service_api::commands::authoring::SuggestWordingInput => ::ordin_service_api::commands::authoring::PartDraftView, Any, Change, Interactive;
    authoring import authoring_import => ::ordin_service_api::commands::authoring::ImportInput => ::ordin_service_api::commands::authoring::DraftRef, Any, Change, Interactive;
    authoring apply_fix authoring_apply_fix => ::ordin_service_api::commands::authoring::ApplyFixInput => ::ordin_service_api::commands::authoring::DraftRef, Any, Change, Interactive;
    authoring publish authoring_publish => ::ordin_service_api::commands::authoring::DraftRef => ::ordin_service_api::Done, Any, Change, Interactive;
    authoring send_change authoring_send_change => ::ordin_service_api::commands::authoring::DraftRef => ::ordin_service_api::Done, Any, Change, Interactive;
    authoring discard authoring_discard => ::ordin_service_api::commands::authoring::DraftRef => ::ordin_service_api::Done, Any, Change, Interactive;
    authoring list authoring_list => ::ordin_service_api::commands::authoring::DraftFilter => Vec<::ordin_service_api::commands::authoring::DraftSummary>, Any, Read, Interactive;
    authoring agent_draft authoring_agent_draft => ::ordin_service_api::commands::authoring::AgentDraftId => ::ordin_service_api::commands::authoring::AgentDraftView, Any, Read, Interactive;
    authoring part_draft authoring_part_draft => ::ordin_service_api::commands::authoring::PartDraftId => ::ordin_service_api::commands::authoring::PartDraftView, Any, Read, Interactive;
    handover open_draft handover_open_draft => ::ordin_service_api::commands::handover::OpenDraftInput => ::ordin_service_api::commands::handover::HandoverDraftView, Any, Change, Interactive;
    handover update_draft handover_update_draft => ::ordin_service_api::commands::handover::UpdateDraftInput => ::ordin_service_api::commands::handover::HandoverDraftView, Any, Change, Interactive;
    handover find_people handover_find_people => ::ordin_service_api::commands::handover::FindPeopleInput => Vec<::ordin_service_api::commands::handover::PersonChoice>, Any, Read, Interactive;
    handover hand_over handover_hand_over => ::ordin_service_api::commands::handover::HandoverHandOverInput => ::ordin_service_api::commands::handover::ApprovalId, Any, Change, Interactive;
    handover take_back handover_take_back => ::ordin_service_api::commands::handover::HandoverTakeBackInput => ::ordin_service_api::commands::handover::ApprovalId, Any, Change, Interactive;
    handover remind handover_remind => ::ordin_service_api::commands::handover::HandoverRemindInput => ::ordin_service_api::Done, Any, Change, Interactive;
    handover change_and_hand_over_again handover_change_and_hand_over_again => ::ordin_service_api::commands::handover::HandoverChangeAndHandOverAgainInput => ::ordin_service_api::commands::handover::HandoverDraftView, Any, Change, Interactive;
    handover check_now handover_check_now => ::ordin_service_api::commands::handover::HandoverCheckNowInput => u32, Any, Change, Interactive;
    handover open handover_open => ::ordin_service_api::commands::handover::HandoverOpenInput => ::ordin_service_api::commands::handover::HandoverScreen, Any, Change, Interactive;
    handover accept_and_start handover_accept_and_start => ::ordin_service_api::commands::handover::AcceptInput => ::ordin_service_api::commands::handover::WorkspaceId, Any, Change, Interactive;
    handover return_options handover_return_options => ::ordin_service_api::commands::handover::HandoverReturnOptionsInput => Vec<::ordin_service_api::commands::handover::ReturnOption>, Any, Read, Interactive;
    handover return_to handover_return_to => ::ordin_service_api::commands::handover::ReturnInput => ::ordin_service_api::commands::handover::ApprovalId, Any, Change, Interactive;
    handover follow_stage handover_follow_stage => ::ordin_service_api::commands::handover::FollowStageInput => ::ordin_service_api::commands::handover::WorkspaceStage, Any, Change, Interactive;
    handover stop_following handover_stop_following => ::ordin_service_api::commands::handover::HandoverStopFollowingInput => ::ordin_service_api::Done, Any, Change, Interactive;
    handover start_workspace_for_stage handover_start_workspace_for_stage => ::ordin_service_api::commands::handover::StartForStageInput => ::ordin_service_api::commands::handover::WorkspaceId, Any, Change, Interactive;
    handover stage_of handover_stage_of => ::ordin_service_api::commands::handover::HandoverStageOfInput => Option<::ordin_service_api::commands::handover::StageView>, Any, Read, Interactive;
    handover lifecycle_view handover_lifecycle_view => ::ordin_service_api::commands::handover::HandoverLifecycleViewInput => ::ordin_service_api::commands::handover::LifecycleView, Any, Read, Interactive;
    handover list handover_list => ::ordin_service_api::commands::handover::HandoverListInput => Vec<::ordin_service_api::commands::handover::HandoverLine>, Any, Read, Interactive;
    handover open_link handover_open_link => ::ordin_service_api::commands::handover::HandoverOpenLinkInput => ::ordin_service_api::commands::handover::LinkOpened, Local, Change, Interactive;
    projects open projects_open => ::ordin_service_api::commands::projects::ProjectsOpenInput => ::ordin_service_api::commands::projects::Project, Local, Change, Interactive;
    projects get projects_get => ::ordin_service_api::commands::projects::ProjectsGetInput => ::ordin_service_api::commands::projects::Project, Local, Read, Interactive;
    projects for_place projects_for_place => ::ordin_service_api::commands::projects::ProjectsForPlaceInput => Option<::ordin_service_api::commands::projects::Project>, Local, Read, Interactive;
    projects coding_task projects_coding_task => ::ordin_service_api::commands::projects::ProjectsCodingTaskInput => ::ordin_service_api::commands::projects::CodingTask, Local, Read, Interactive;
    projects workflow_branches projects_workflow_branches => ::ordin_service_api::commands::projects::ProjectsWorkflowBranchesInput => Vec<::ordin_service_api::commands::projects::WorkflowBranch>, Local, Read, Interactive;
    projects bring_in_branch projects_bring_in_branch => ::ordin_service_api::commands::projects::ProjectsBringInBranchInput => ::ordin_service_api::commands::projects::ReviewTask, Local, Change, Interactive;
    projects push_branch projects_push_branch => ::ordin_service_api::commands::projects::ProjectsPushBranchInput => ::ordin_service_api::commands::projects::ProjectsPushBranchResult, Local, Change, Interactive;
    projects remove_branch projects_remove_branch => ::ordin_service_api::commands::projects::ProjectsRemoveBranchInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects close projects_close => ::ordin_service_api::commands::projects::ProjectsCloseInput => ::ordin_service_api::commands::projects::Project, Local, Change, Interactive;
    projects status projects_status => ::ordin_service_api::commands::projects::ProjectsStatusInput => Vec<::ordin_service_api::commands::projects::StatusEntry>, Local, Read, Interactive;
    projects diff projects_diff => ::ordin_service_api::commands::projects::ProjectsDiffInput => String, Local, Read, Interactive;
    projects history projects_history => ::ordin_service_api::commands::projects::ProjectsHistoryInput => Vec<::ordin_service_api::commands::projects::CommitSummary>, Local, Read, Interactive;
    projects branches projects_branches => ::ordin_service_api::commands::projects::ProjectsBranchesInput => Vec<String>, Local, Read, Interactive;
    projects create_branch projects_create_branch => ::ordin_service_api::commands::projects::ProjectsCreateBranchInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects switch_branch projects_switch_branch => ::ordin_service_api::commands::projects::ProjectsSwitchBranchInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects commit projects_commit => ::ordin_service_api::commands::projects::ProjectsCommitInput => ::ordin_service_api::commands::projects::CommitSummary, Local, Change, Interactive;
    projects push projects_push => ::ordin_service_api::commands::projects::ProjectsPushInput => ::ordin_service_api::commands::projects::PushOutcome, Local, Change, Interactive;
    projects save_file projects_save_file => ::ordin_service_api::commands::projects::ProjectsSaveFileInput => ::ordin_service_api::commands::projects::FileVersionId, Local, Change, Interactive;
    projects review projects_review => ::ordin_service_api::commands::projects::ProjectsReviewInput => Vec<::ordin_service_api::commands::projects::ReviewTask>, Local, Read, Interactive;
    projects decide_entry projects_decide_entry => ::ordin_service_api::commands::projects::ProjectsDecideEntryInput => ::ordin_service_api::commands::projects::DecisionOutcome, Local, Change, Interactive;
    projects undo_change projects_undo_change => ::ordin_service_api::commands::projects::ProjectsUndoChangeInput => ::ordin_service_api::commands::projects::CodingTask, Local, Change, Interactive;
    projects merge_run projects_merge_run => ::ordin_service_api::commands::projects::ProjectsMergeRunInput => ::ordin_service_api::commands::projects::MergeOutcome, Local, Change, Interactive;
    projects discard_run projects_discard_run => ::ordin_service_api::commands::projects::ProjectsDiscardRunInput => ::ordin_service_api::commands::projects::CodingTask, Local, Change, Interactive;
    projects run_check projects_run_check => ::ordin_service_api::commands::projects::ProjectsRunCheckInput => ::ordin_service_api::commands::projects::ProjectCheckResult, Local, Change, Interactive;
    projects git_host_settings projects_git_host_settings => ::ordin_service_api::commands::projects::ProjectsGitHostSettingsInput => Vec<::ordin_service_api::commands::projects::GithubOperationSetting>, Local, Read, Interactive;
    projects set_git_host_approval projects_set_git_host_approval => ::ordin_service_api::commands::projects::ProjectsSetGitHostApprovalInput => ::ordin_service_api::commands::projects::GithubOperationSetting, Local, Change, Interactive;
    projects language_plugins projects_language_plugins => ::ordin_service_api::commands::projects::ProjectsLanguagePluginsInput => Vec<::ordin_service_api::commands::projects::LanguagePlugin>, Local, Read, Interactive;
    projects configure_language projects_configure_language => ::ordin_service_api::commands::projects::ProjectsConfigureLanguageInput => ::ordin_service_api::commands::projects::LanguagePlugin, Local, Change, Interactive;
    projects restart_language_server projects_restart_language_server => ::ordin_service_api::commands::projects::ProjectsRestartLanguageServerInput => ::ordin_service_api::commands::projects::ProjectsRestartLanguageServerResult, Local, Change, Interactive;
    projects set_language_server_path projects_set_language_server_path => ::ordin_service_api::commands::projects::ProjectsSetLanguageServerPathInput => ::ordin_service_api::commands::projects::LanguagePlugin, Any, Change, Interactive;
    projects check_language_helper projects_check_language_helper => ::ordin_service_api::commands::projects::ProjectsCheckLanguageHelperInput => ::ordin_service_api::commands::projects::LanguageHelperHealth, Local, Read, Interactive;
    projects install_language_helper projects_install_language_helper => ::ordin_service_api::commands::projects::ProjectsInstallLanguageHelperInput => ::ordin_service_api::commands::projects::LanguageHelperHealth, Local, Change, Interactive;
    projects language_servers_answer projects_language_servers_answer => ::ordin_service_api::commands::projects::ProjectsLanguageServersAnswerInput => Option<bool>, Local, Read, Interactive;
    projects answer_language_servers projects_answer_language_servers => ::ordin_service_api::commands::projects::ProjectsAnswerLanguageServersInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects editor_open projects_editor_open => ::ordin_service_api::commands::projects::ProjectsEditorOpenInput => ::ordin_service_api::commands::projects::EditorSession, Local, Change, Interactive;
    projects lsp_send projects_lsp_send => ::ordin_service_api::commands::projects::ProjectsLspSendInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects editor_close projects_editor_close => ::ordin_service_api::commands::projects::ProjectsEditorCloseInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects ides projects_ides => ::ordin_service_api::commands::projects::ProjectsIdesInput => Vec<::ordin_service_api::commands::projects::Ide>, Local, Read, Interactive;
    projects set_ide_enabled projects_set_ide_enabled => ::ordin_service_api::commands::projects::ProjectsSetIdeEnabledInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects open_in_ide projects_open_in_ide => ::ordin_service_api::commands::projects::ProjectsOpenInIdeInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects terminal_open projects_terminal_open => ::ordin_service_api::commands::projects::ProjectsTerminalOpenInput => ::ordin_service_api::commands::projects::StreamId, Local, Change, Interactive;
    projects terminal_input projects_terminal_input => ::ordin_service_api::commands::projects::ProjectsTerminalInputInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects terminal_resize projects_terminal_resize => ::ordin_service_api::commands::projects::ProjectsTerminalResizeInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects terminal_close projects_terminal_close => ::ordin_service_api::commands::projects::ProjectsTerminalCloseInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects check_now projects_check_now => ::ordin_service_api::commands::projects::ProjectsCheckNowInput => ::ordin_service_api::commands::projects::ProjectFetchOutcome, Local, Change, Interactive;
    projects set_check_commands projects_set_check_commands => ::ordin_service_api::commands::projects::ProjectsSetCheckCommandsInput => ::ordin_service_api::commands::projects::Project, Any, Change, Interactive;
    projects remote_branches projects_remote_branches => ::ordin_service_api::commands::projects::ProjectsRemoteBranchesInput => ::ordin_service_api::commands::projects::RemoteBranches, Local, Read, Interactive;
    projects start_clone projects_start_clone => ::ordin_service_api::commands::projects::ProjectsStartCloneInput => ::ordin_service_api::commands::projects::ProjectsStartCloneResult, Local, Change, Interactive;
    projects clone_progress projects_clone_progress => ::ordin_service_api::commands::projects::ProjectsCloneProgressInput => ::ordin_service_api::commands::projects::CloneProgress, Local, Read, Interactive;
    projects cancel_clone projects_cancel_clone => ::ordin_service_api::commands::projects::ProjectsCancelCloneInput => ::ordin_service_api::Done, Local, Change, Interactive;
    projects clone_removal_facts projects_clone_removal_facts => ::ordin_service_api::commands::projects::ProjectsCloneRemovalFactsInput => ::ordin_service_api::commands::projects::CloneRemovalFacts, Local, Read, Interactive;
    projects delete_downloaded_copy projects_delete_downloaded_copy => ::ordin_service_api::commands::projects::ProjectsDeleteDownloadedCopyInput => ::ordin_service_api::Done, Local, Change, Interactive;
    usage get_settings usage_get_settings => ::ordin_service_api::commands::usage::UsageGetSettingsInput => ::ordin_service_api::commands::usage::UsageSettings, Any, Read, Interactive;
    usage update_settings usage_update_settings => ::ordin_service_api::commands::usage::UsageSettingsChange => ::ordin_service_api::commands::usage::UsageSettings, Any, Change, Interactive;
    usage today usage_today => ::ordin_service_api::commands::usage::UsageTodayInput => ::ordin_service_api::commands::usage::Today, Any, Read, Interactive;
    identity list identity_list => ::ordin_service_api::commands::identity::IdentityListInput => ::ordin_service_api::commands::identity::IdentityListResult, Any, Read, Interactive;
    identity sign_in identity_sign_in => ::ordin_service_api::commands::identity::IdentitySignInInput => ::ordin_service_api::commands::identity::SignInChallenge, Any, Change, Interactive;
    identity sign_in_wait identity_sign_in_wait => ::ordin_service_api::commands::identity::IdentitySignInWaitInput => ::ordin_service_api::commands::identity::CredentialView, Any, Change, WaitsForPerson;
    identity sign_in_cancel identity_sign_in_cancel => ::ordin_service_api::commands::identity::IdentitySignInCancelInput => ::ordin_service_api::Done, Any, Change, Interactive;
    identity complete_relayed_sign_in identity_complete_relayed_sign_in => ::ordin_service_api::commands::identity::IdentityCompleteRelayedSignInInput => ::ordin_service_api::commands::identity::CredentialView, Any, Change, Interactive;
    identity sign_out identity_sign_out => ::ordin_service_api::commands::identity::IdentitySignOutInput => ::ordin_service_api::Done, Any, Change, Interactive;
    identity save_mail_password identity_save_mail_password => ::ordin_service_api::commands::identity::IdentitySaveMailPasswordInput => ::ordin_service_api::commands::identity::CredentialView, Any, Change, Interactive;
    identity save_gitlab_token identity_save_gitlab_token => ::ordin_service_api::commands::identity::IdentitySaveGitlabTokenInput => ::ordin_service_api::commands::identity::CredentialView, Any, Change, Interactive;
    identity save_github_token identity_save_github_token => ::ordin_service_api::commands::identity::IdentitySaveGithubTokenInput => ::ordin_service_api::commands::identity::CredentialView, Any, Change, Interactive;
    identity import_client_certificate identity_import_client_certificate => ::ordin_service_api::commands::identity::IdentityImportClientCertificateInput => ::ordin_service_api::commands::identity::IdentityImportClientCertificateResult, Local, Change, WaitsForPerson;
    setup status setup_status => ::ordin_service_api::commands::setup::SetupStatusInput => ::ordin_service_api::commands::setup::SetupStatusResult, Any, Read, Interactive;
    setup run_guided setup_run_guided => ::ordin_service_api::commands::setup::SetupRunGuidedInput => ::ordin_service_api::commands::setup::SetupReport, Any, Change, WaitsForPerson;
    setup check_now setup_check_now => ::ordin_service_api::commands::setup::SetupCheckNowInput => ::ordin_service_api::commands::setup::SetupReport, Any, Change, Interactive;
    setup sign_in_harness setup_sign_in_harness => ::ordin_service_api::commands::setup::SetupSignInHarnessInput => ::ordin_service_api::commands::setup::HarnessAttachment, Any, Change, WaitsForPerson;
    setup choose_harness setup_choose_harness => ::ordin_service_api::commands::setup::ChooseHarness => ::ordin_service_api::commands::setup::ChooseHarnessResult, Local, Change, Interactive;
    setup update_offer setup_update_offer => ::ordin_service_api::commands::setup::SetupUpdateOfferInput => ::ordin_service_api::commands::setup::SetupUpdateOfferResult, Local, Read, Interactive;
    setup install_update setup_install_update => ::ordin_service_api::commands::setup::SetupInstallUpdateInput => ::ordin_service_api::Done, Local, Change, Interactive;
    localisation get_settings localisation_get_settings => ::ordin_service_api::commands::localisation::LocalisationGetSettingsInput => ::ordin_service_api::commands::localisation::LocalisationGetSettingsResult, Any, Read, Interactive;
    localisation set_locale localisation_set_locale => ::ordin_service_api::commands::localisation::LocalisationSetLocaleInput => ::ordin_service_api::commands::localisation::ActiveLocale, Any, Change, Interactive;
    localisation get_catalogue localisation_get_catalogue => ::ordin_service_api::commands::localisation::LocalisationGetCatalogueInput => ::ordin_service_api::commands::localisation::CatalogueText, Any, Read, Interactive;
    localisation list_languages localisation_list_languages => ::ordin_service_api::commands::localisation::LocalisationListLanguagesInput => ::ordin_service_api::commands::localisation::LocalisationListLanguagesResult, Any, Read, Interactive;
    localisation list_messages localisation_list_messages => ::ordin_service_api::commands::localisation::LocalisationListMessagesInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::localisation::MessageRow>, Any, Read, Interactive;
    localisation edit_message localisation_edit_message => ::ordin_service_api::commands::localisation::LocalisationEditMessageInput => ::ordin_service_api::commands::localisation::MessageRow, Any, Change, Interactive;
    localisation restore_message localisation_restore_message => ::ordin_service_api::commands::localisation::LocalisationRestoreMessageInput => ::ordin_service_api::commands::localisation::MessageRow, Any, Change, Interactive;
    localisation restore_language localisation_restore_language => ::ordin_service_api::commands::localisation::LocalisationRestoreLanguageInput => ::ordin_service_api::commands::localisation::LanguageSummary, Any, Change, Interactive;
    localisation mark_reviewed localisation_mark_reviewed => ::ordin_service_api::commands::localisation::LocalisationMarkReviewedInput => ::ordin_service_api::commands::localisation::LanguageSummary, Any, Change, Interactive;
    localisation confirm_language localisation_confirm_language => ::ordin_service_api::commands::localisation::LocalisationConfirmLanguageInput => ::ordin_service_api::commands::localisation::LanguageSummary, Any, Change, Interactive;
    localisation remove_language localisation_remove_language => ::ordin_service_api::commands::localisation::LocalisationRemoveLanguageInput => ::ordin_service_api::Done, Any, Change, Interactive;
    localisation export_language localisation_export_language => ::ordin_service_api::commands::localisation::LocalisationExportLanguageInput => ::ordin_service_api::commands::localisation::LanguageFile, Any, Read, Interactive;
    localisation import_language localisation_import_language => ::ordin_service_api::commands::localisation::LocalisationImportLanguageInput => ::ordin_service_api::commands::localisation::ImportReport, Any, Change, Interactive;
    brand get brand_get => ::ordin_service_api::commands::brand::BrandGetInput => ::ordin_service_api::commands::brand::BrandGetResult, Local, Read, Interactive;
    brand get_asset brand_get_asset => ::ordin_service_api::commands::brand::BrandGetAssetInput => ::ordin_service_api::commands::brand::AssetBytes, Local, Read, Interactive;
    dictation get_availability dictation_get_availability => ::ordin_service_api::commands::dictation::DictationGetAvailabilityInput => ::ordin_service_api::commands::dictation::DictationAvailability, Local, Read, Interactive;
    dictation start dictation_start => ::ordin_service_api::commands::dictation::DictationStartInput => ::ordin_service_api::commands::dictation::DictationStartResult, Local, Change, Interactive;
    dictation stop dictation_stop => ::ordin_service_api::commands::dictation::DictationStopInput => ::ordin_service_api::Done, Local, Change, Interactive;
    dictation cancel dictation_cancel => ::ordin_service_api::commands::dictation::DictationCancelInput => ::ordin_service_api::Done, Local, Change, Interactive;
    servers list servers_list => ::ordin_service_api::Done => Vec<::ordin_service_api::commands::ServerView>, Local, Read, Interactive;
    servers connect servers_connect => ::ordin_service_api::commands::ConnectServer => ::ordin_service_api::commands::ServerView, Local, Change, Interactive;
    servers disconnect servers_disconnect => ::ordin_service_api::commands::ServerRef => ::ordin_service_api::Done, Local, Change, Interactive;
    servers remove servers_remove => ::ordin_service_api::commands::ServerRef => ::ordin_service_api::Done, Local, Change, Interactive;
    team_knowledge add_read_folder team_knowledge_add_read_folder => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeAddReadFolderInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    team_knowledge stop_reading team_knowledge_stop_reading => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStopReadingInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    team_knowledge adopt team_knowledge_adopt => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeAdoptInput => ::ordin_service_api::commands::team_knowledge::AdoptResult, Any, Change, Interactive;
    team_knowledge adopt_again team_knowledge_adopt_again => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeAdoptAgainInput => ::ordin_service_api::commands::team_knowledge::AdoptResult, Any, Change, Interactive;
    team_knowledge keep_as_is team_knowledge_keep_as_is => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeKeepAsIsInput => ::ordin_service_api::Done, Any, Change, Interactive;
    team_knowledge set_description team_knowledge_set_description => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeSetDescriptionInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Change, Interactive;
    team_knowledge check_recall team_knowledge_check_recall => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeCheckRecallInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Any, Read, Interactive;
    // A team workspace (ADR-121): Local, never over the Remote API.
    // spec: ordin-desktop/components/ServiceApi#SVC-TW-1
    team_knowledge workspace_share_preview team_knowledge_workspace_share_preview => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeWorkspaceSharePreviewInput => ::ordin_service_api::commands::team_knowledge::TeamWorkspaceSharePreview, Local, Read, Interactive;
    team_knowledge share_workspace team_knowledge_share_workspace => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeShareWorkspaceInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge workspace_open_preview team_knowledge_workspace_open_preview => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeWorkspaceOpenPreviewInput => ::ordin_service_api::commands::team_knowledge::TeamWorkspaceOpenPreview, Local, Read, Interactive;
    team_knowledge open_workspace team_knowledge_open_workspace => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeOpenWorkspaceInput => ::ordin_service_api::commands::team_knowledge::TeamWorkspaceOpened, Local, Change, Interactive;
    team_knowledge start_workspace team_knowledge_start_workspace => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStartWorkspaceInput => ::ordin_service_api::commands::team_knowledge::TeamWorkspaceOpened, Local, Change, Interactive;
    team_knowledge pending_grants team_knowledge_pending_grants => ::ordin_service_api::commands::team_knowledge::TeamKnowledgePendingGrantsInput => Vec<::ordin_service_api::commands::team_knowledge::TeamPendingGrantView>, Local, Read, Interactive;
    team_knowledge allow_grant team_knowledge_allow_grant => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeAllowGrantInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge decline_grant team_knowledge_decline_grant => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeDeclineGrantInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge activity team_knowledge_activity => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeActivityInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::team_knowledge::TeamActivityView>, Local, Read, Interactive;
    // Amended January 2026 (the user's decision): Change… after sharing reads its own choices.
    team_knowledge results_choices team_knowledge_results_choices => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeResultsChoicesInput => ::ordin_service_api::commands::team_knowledge::TeamResultsChoices, Local, Read, Interactive;
    team_knowledge set_results_place team_knowledge_set_results_place => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeSetResultsPlaceInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge leave_workspace team_knowledge_leave_workspace => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeLeaveWorkspaceInput => ::ordin_service_api::Done, Local, Change, Interactive;
    // A team workspace stays in step by itself (ADR-141): Local, never over the Remote API.
    // spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-1
    team_knowledge sync_now team_knowledge_sync_now => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeSyncNowInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge pause_sync team_knowledge_pause_sync => ::ordin_service_api::commands::team_knowledge::TeamKnowledgePauseSyncInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge resume_sync team_knowledge_resume_sync => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeResumeSyncInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge keep_in_step team_knowledge_keep_in_step => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeKeepInStepInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    team_knowledge copy_folder team_knowledge_copy_folder => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeCopyFolderInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-9
    team_knowledge minutes_shared team_knowledge_minutes_shared => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeMinutesSharedInput => ::ordin_service_api::commands::team_knowledge::TeamMinutesShared, Local, Read, Interactive;
    team_knowledge share_minutes team_knowledge_share_minutes => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeShareMinutesInput => ::ordin_service_api::Done, Local, Change, Interactive;
    // spec: ordin-desktop/components/ServiceApi#SVC-KOB-1
    knowledge link_targets knowledge_link_targets => ::ordin_service_api::commands::knowledge::KnowledgeLinkTargetsInput => ::ordin_service_api::commands::knowledge::KnowledgeLinkTargetsResult, Any, Read, Interactive;
    knowledge page_headings knowledge_page_headings => ::ordin_service_api::commands::knowledge::KnowledgePageHeadingsInput => ::ordin_service_api::commands::knowledge::KnowledgePageHeadingsResult, Any, Read, Interactive;
    knowledge list_read_pages knowledge_list_read_pages => ::ordin_service_api::commands::knowledge::KnowledgeListReadPagesInput => ::ordin_service_api::commands::knowledge::KnowledgeListReadPagesResult, Any, Read, Interactive;
    memory things memory_things => ::ordin_service_api::commands::memory::MemoryThingsInput => ::ordin_service_api::commands::memory::ThingPage, Any, Read, Interactive;
    memory thing memory_thing => ::ordin_service_api::commands::memory::MemoryThingInput => ::ordin_service_api::commands::memory::ThingDetail, Any, Read, Interactive;
    memory fact_history memory_fact_history => ::ordin_service_api::commands::memory::MemoryFactHistoryInput => ::ordin_service_api::commands::memory::FactHistoryView, Any, Read, Interactive;
    memory fact_origins memory_fact_origins => ::ordin_service_api::commands::memory::MemoryFactOriginsInput => ::ordin_service_api::commands::memory::OriginsView, Any, Read, Interactive;
    memory keep memory_keep => ::ordin_service_api::commands::memory::MemoryKeepInput => ::ordin_service_api::commands::memory::FactView, Any, Change, Interactive;
    memory used memory_used => ::ordin_service_api::commands::memory::MemoryUsedInput => ::ordin_service_api::commands::memory::MemoryUsedView, Any, Read, Interactive;
    memory remembered_in_run memory_remembered_in_run => ::ordin_service_api::commands::memory::MemoryRememberedInRunInput => ::ordin_service_api::commands::memory::RememberedInRun, Any, Read, Interactive;
    memory correct_link memory_correct_link => ::ordin_service_api::commands::memory::MemoryCorrectLinkInput => ::ordin_service_api::commands::memory::LinkView, Any, Change, Interactive;
    memory forget_link memory_forget_link => ::ordin_service_api::commands::memory::MemoryForgetLinkInput => ::ordin_service_api::commands::memory::LinkForgetReceipt, Any, Change, Interactive;
    memory thing_count memory_thing_count => ::ordin_service_api::commands::memory::MemoryThingCountInput => ::ordin_service_api::commands::memory::ThingCount, Any, Read, Interactive;
    memory forget_thing memory_forget_thing => ::ordin_service_api::commands::memory::MemoryForgetThingInput => ::ordin_service_api::commands::memory::ThingForgetReceipt, Any, Change, Interactive;
    memory same_as memory_same_as => ::ordin_service_api::commands::memory::MemorySameAsInput => ::ordin_service_api::commands::memory::ThingView, Any, Change, Interactive;
    memory forget_count memory_forget_count => ::ordin_service_api::commands::memory::MemoryForgetCountInput => ::ordin_service_api::commands::memory::ForgetCount, Any, Read, Interactive;
    memory count_everything memory_count_everything => ::ordin_service_api::commands::memory::MemoryCountEverythingInput => ::ordin_service_api::commands::memory::EverythingCount, Local, Read, Interactive;
    memory forget_everything memory_forget_everything => ::ordin_service_api::commands::memory::MemoryForgetEverythingInput => ::ordin_service_api::commands::memory::EverythingForgotten, Local, Change, Interactive;
    knowledge_agents list knowledge_agents_list => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsListInput => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsListResult, Any, Read, Interactive;
    knowledge_agents add knowledge_agents_add => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsAddInput => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsAddResult, Any, Change, Interactive;
    knowledge_agents remove knowledge_agents_remove => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
    knowledge_agents details knowledge_agents_details => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsDetailsInput => ::ordin_service_api::commands::knowledge_agents::KnowledgeAgentsDetailsResult, Any, Read, Interactive;
    memory more_found memory_more_found => ::ordin_service_api::commands::memory::MemoryMoreFoundInput => ::ordin_service_api::commands::memory::MoreFoundView, Any, Read, Interactive;
    memory vocabulary memory_vocabulary => ::ordin_service_api::commands::memory::MemoryVocabularyInput => ::ordin_service_api::commands::memory::VocabularyView, Any, Read, Interactive;
    memory rename_term memory_rename_term => ::ordin_service_api::commands::memory::MemoryRenameTermInput => ::ordin_service_api::commands::memory::TermView, Any, Change, Interactive;
    memory merge_term memory_merge_term => ::ordin_service_api::commands::memory::MemoryMergeTermInput => ::ordin_service_api::commands::memory::MergeTermReceipt, Any, Change, Interactive;
    memory merge_stance memory_merge_stance => ::ordin_service_api::commands::memory::MemoryMergeStanceInput => ::ordin_service_api::commands::memory::StanceView, Any, Change, Interactive;
    memory stances_not_alike memory_stances_not_alike => ::ordin_service_api::commands::memory::MemoryStancesNotAlikeInput => ::ordin_service_api::Done, Any, Change, Interactive;
    memory keep_conflict_side memory_keep_conflict_side => ::ordin_service_api::commands::memory::MemoryKeepConflictSideInput => ::ordin_service_api::commands::memory::FactView, Any, Change, Interactive;
    memory passages memory_passages => ::ordin_service_api::commands::memory::MemoryPassagesInput => ::ordin_service_api::commands::memory::PassagePage, Any, Read, Interactive;
    memory diagram memory_diagram => ::ordin_service_api::commands::memory::MemoryDiagramInput => ::ordin_service_api::commands::memory::DiagramView, Any, Read, Interactive;
    memory thing_topics memory_thing_topics => ::ordin_service_api::commands::memory::MemoryThingTopicsInput => ::ordin_service_api::commands::memory::ThingTopicsView, Any, Read, Interactive;
    memory set_thing_topic memory_set_thing_topic => ::ordin_service_api::commands::memory::MemorySetThingTopicInput => ::ordin_service_api::commands::memory::ThingTopicsView, Any, Change, Interactive;
    setup check_update setup_check_update => ::ordin_service_api::commands::setup::SetupCheckUpdateInput => ::ordin_service_api::commands::setup::SetupCheckUpdateResult, Local, Change, Interactive;
    setup whats_new setup_whats_new => ::ordin_service_api::commands::setup::SetupWhatsNewInput => ::ordin_service_api::commands::setup::SetupWhatsNewResult, Local, Read, Interactive;
    setup whats_new_seen setup_whats_new_seen => ::ordin_service_api::commands::setup::SetupWhatsNewSeenInput => ::ordin_service_api::Done, Local, Change, Interactive;
    setup server_update setup_server_update => ::ordin_service_api::commands::setup::SetupServerUpdateInput => ::ordin_service_api::commands::setup::SetupServerUpdateResult, Any, Read, Interactive;
    setup update_server setup_update_server => ::ordin_service_api::commands::setup::SetupUpdateServerInput => ::ordin_service_api::commands::setup::SetupUpdateServerResult, Any, Change, Interactive;
    $($extra)*
}
    };
}

/// Appends the rows of the remote team modules to `$extra` when the crate is built with the
/// `team-workspace` switch (SVC-TS-1).
#[cfg(not(feature = "team-workspace"))]
macro_rules! with_team_server {
    ($d:tt; $($extra:tt)*) => {
        catalogue_rows! { $d; $($extra)* }
    };
}

// *Remote* in SVC-TS-1 is `Any`: served over the Remote API, by the one backend that has the groups.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[cfg(feature = "team-workspace")]
macro_rules! with_team_server {
    ($d:tt; $($extra:tt)*) => {
        catalogue_rows! {
            $d;
            $($extra)*
            team carrier team_carrier => ::ordin_service_api::commands::team_server::TeamCarrierInput => ::ordin_service_api::commands::team_server::TeamCarrierRef, Local, Read, Interactive;
            team move team_move => ::ordin_service_api::commands::team_server::TeamMoveInput => ::ordin_service_api::commands::team_server::TeamMoved, Local, Change, Transfer;
            team open_from_server team_open_from_server => ::ordin_service_api::commands::team_server::TeamOpenFromServerInput => ::ordin_service_api::commands::workspaces::Workspace, Local, Change, Interactive;
            team mine team_mine => ::ordin_service_api::Done => Vec<::ordin_service_api::commands::team_server::TeamMine>, Any, Read, Interactive;
            team members team_members => ::ordin_service_api::commands::team_server::TeamIdInput => Vec<::ordin_service_api::commands::team_server::TeamMember>, Any, Read, Interactive;
            team invite team_invite => ::ordin_service_api::commands::team_server::TeamInviteInput => ::ordin_service_api::commands::team_server::TeamInvited, Any, Change, Interactive;
            team set_role team_set_role => ::ordin_service_api::commands::team_server::TeamSetRoleInput => ::ordin_service_api::Done, Any, Change, Interactive;
            team remove team_remove => ::ordin_service_api::commands::team_server::TeamRemoveInput => ::ordin_service_api::Done, Any, Change, Interactive;
            team activity team_activity => ::ordin_service_api::commands::team_server::TeamActivityInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::team_server::TeamActivityRow>, Any, Read, Interactive;
            team_sync publish team_sync_publish => ::ordin_service_api::commands::team_server::TeamSyncPublishInput => ::ordin_service_api::commands::team_server::TeamSyncPublished, Any, Change, Transfer;
            team_sync pull team_sync_pull => ::ordin_service_api::commands::team_server::TeamSyncPullInput => ::ordin_service_api::commands::team_server::TeamPullPage, Any, Read, Transfer;
            team_sync put_file team_sync_put_file => ::ordin_service_api::commands::team_server::TeamSyncPutFileInput => ::ordin_service_api::Done, Any, Change, Transfer;
            team_sync get_file team_sync_get_file => ::ordin_service_api::commands::team_server::TeamSyncGetFileInput => ::ordin_service_api::commands::team_server::TeamSyncFile, Any, Read, Transfer;
            team_sync workspaces team_sync_workspaces => ::ordin_service_api::commands::team_server::TeamIdInput => Vec<::ordin_service_api::commands::team_server::TeamSyncWorkspace>, Any, Read, Interactive;
            team_sync mark_moved team_sync_mark_moved => ::ordin_service_api::commands::team_server::TeamSyncMarkMovedInput => ::ordin_service_api::Done, Any, Change, Interactive;
            team_memory search team_memory_search => ::ordin_service_api::commands::team_server::TeamMemorySearchInput => Vec<::ordin_service_api::commands::team_server::TeamFact>, Any, Read, Interactive;
            register_shared publish register_shared_publish => ::ordin_service_api::commands::team_server::RegisterSharedPublishInput => ::ordin_service_api::commands::team_server::RegisterSharedPublished, Any, Change, Transfer;
            register_shared pull register_shared_pull => ::ordin_service_api::commands::team_server::RegisterSharedPullInput => ::ordin_service_api::commands::team_server::RegisterSharedPage, Any, Read, Transfer;
            register_shared pull_planning register_shared_pull_planning => ::ordin_service_api::commands::team_server::RegisterSharedPullPlanningInput => ::ordin_service_api::commands::team_server::RegisterSharedPage, Any, Read, Transfer;
            register_shared read register_shared_read => ::ordin_service_api::commands::team_server::RegisterSharedReadInput => ::ordin_service_api::commands::team_server::RegisterSharedAnswer, Any, Read, Interactive;
            team_knowledge sources team_knowledge_sources => ::ordin_service_api::commands::team_server::TeamIdInput => Vec<::ordin_service_api::commands::team_server::KnowledgeSource>, Any, Read, Interactive;
            team_knowledge add_source team_knowledge_add_source => ::ordin_service_api::commands::team_server::TeamKnowledgeAddSourceInput => ::ordin_service_api::commands::team_server::KnowledgeSource, Any, Change, Interactive;
            team_knowledge remove_source team_knowledge_remove_source => ::ordin_service_api::commands::team_server::TeamKnowledgeRemoveSourceInput => ::ordin_service_api::Done, Any, Change, Interactive;
            team_knowledge set_nightly_check team_knowledge_set_nightly_check => ::ordin_service_api::commands::team_server::TeamKnowledgeNightlyInput => ::ordin_service_api::Done, Any, Change, Interactive;
        }
    };
}

/// Appends the `register` rows to `$extra` when the crate is built with that switch (SVC-RG-1).
#[cfg(not(feature = "register"))]
macro_rules! with_register {
    ($d:tt; $($extra:tt)*) => {
        with_team_server! { $d; $($extra)* }
    };
}

// spec: ordin-desktop/components/ServiceApi#SVC-RG-1
#[cfg(feature = "register")]
macro_rules! with_register {
    ($d:tt; $($extra:tt)*) => {
        with_team_server! {
            $d;
            $($extra)*
            register status register_status => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::RegisterStatus, Local, Read, Interactive;
            register search register_search => ::ordin_service_api::commands::register::SearchInput => ::ordin_service_api::commands::register::ElementPage, Local, Read, Interactive;
            register get register_get => ::ordin_service_api::commands::register::RegisterItemInput => ::ordin_service_api::commands::register::ElementDetail, Local, Read, Interactive;
            register neighbours register_neighbours => ::ordin_service_api::commands::register::NeighboursRequest => ::ordin_service_api::commands::register::NeighboursAnswer, Local, Read, Interactive;
            register history register_history => ::ordin_service_api::commands::register::HistoryInput => ::ordin_service_api::commands::register::HistoryAnswer, Local, Read, Interactive;
            register report register_report => ::ordin_service_api::commands::register::ReportRequest => ::ordin_service_api::commands::register::ReportAnswer, Local, Read, Interactive;
            register declarations register_declarations => ::ordin_service_api::commands::register::RegisterAtInput => Vec<::ordin_service_api::commands::register::ExtraFieldDecl>, Local, Read, Interactive;
            register upsert_element register_upsert_element => ::ordin_service_api::commands::register::UpsertElementInput => ::ordin_service_api::commands::register::ElementOut, Local, Change, Interactive;
            register upsert_relation register_upsert_relation => ::ordin_service_api::commands::register::UpsertRelationInput => ::ordin_service_api::commands::register::RelationOut, Local, Change, Interactive;
            register delete register_delete => ::ordin_service_api::commands::register::RegisterIdInput => ::ordin_service_api::Done, Local, Change, Interactive;
            register declare_field register_declare_field => ::ordin_service_api::commands::register::DeclareFieldInput => ::ordin_service_api::Done, Local, Change, Interactive;
            register resolve register_resolve => ::ordin_service_api::commands::register::ResolveInput => ::ordin_service_api::commands::register::ElementOut, Local, Change, Interactive;
            register connect_team register_connect_team => ::ordin_service_api::commands::register::ConnectTeamInput => ::ordin_service_api::commands::register::RegisterStatus, Local, Change, Interactive;
            register publish register_publish => ::ordin_service_api::commands::register::PublishRequest => ::ordin_service_api::commands::register::PublishOutcome, Local, Change, WaitsForPerson;
            register pull register_pull => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::PullOutcome, Local, Change, WaitsForPerson;
            register set_access register_set_access => ::ordin_service_api::commands::register::SetAccessInput => ::ordin_service_api::Done, Local, Change, Interactive;
            register access register_access => ::ordin_service_api::commands::register::AccessInput => ::ordin_service_api::commands::register::AgentAccess, Local, Read, Interactive;
            register confirm_deletion register_confirm_deletion => ::ordin_service_api::commands::register::ConfirmDeletionInput => ::ordin_service_api::Done, Local, Change, Interactive;
            register list_planning register_list_planning => ::ordin_service_api::commands::register::ListPlanningInput => ::ordin_service_api::commands::register::PlanningPage, Local, Read, Interactive;
            register get_planning register_get_planning => ::ordin_service_api::commands::register::RegisterItemInput => ::ordin_service_api::commands::register::PlanningDetail, Local, Read, Interactive;
            register upsert_planning register_upsert_planning => ::ordin_service_api::commands::register::UpsertPlanningInput => ::ordin_service_api::commands::register::PlanningOut, Local, Change, Interactive;
            register resolve_planning register_resolve_planning => ::ordin_service_api::commands::register::ResolveInput => ::ordin_service_api::commands::register::PlanningOut, Local, Change, Interactive;
            register export register_export => ::ordin_service_api::commands::register::RegisterExportInput => ::ordin_service_api::commands::register::RegisterExported, Local, Change, WaitsForPerson;
            register read_import register_read_import => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::ImportPreview, Local, Change, WaitsForPerson;
            register apply_import register_apply_import => ::ordin_service_api::commands::register::ApplyImportInput => ::ordin_service_api::commands::register::ImportDone, Local, Change, WaitsForPerson;
            register leanix_choices register_leanix_choices => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::LeanixChoices, Local, Read, Interactive;
            register leanix_read register_leanix_read => ::ordin_service_api::commands::register::LeanixReadInput => ::ordin_service_api::commands::register::LeanixPreview, Local, Change, WaitsForPerson;
            register leanix_progress register_leanix_progress => ::ordin_service_api::Done => Option<::ordin_service_api::commands::register::LeanixProgress>, Local, Read, Interactive;
            register leanix_stop register_leanix_stop => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
            register leanix_apply register_leanix_apply => ::ordin_service_api::commands::register::LeanixApplyInput => ::ordin_service_api::commands::register::ConnectorDone, Local, Change, WaitsForPerson;
            register count_deletion register_count_deletion => ::ordin_service_api::commands::register::CountDeletionInput => ::ordin_service_api::commands::register::DeleteCount, Local, Read, Interactive;
            register delete_many register_delete_many => ::ordin_service_api::commands::register::DeleteManyInput => ::ordin_service_api::commands::register::DeleteCount, Local, Change, WaitsForPerson;
            register field_use register_field_use => ::ordin_service_api::commands::register::RegisterAtInput => Vec<::ordin_service_api::commands::register::FieldUse>, Local, Read, Interactive;
            register remove_field register_remove_field => ::ordin_service_api::commands::register::RemoveFieldInput => ::ordin_service_api::Done, Local, Change, Interactive;
            register save_pdf register_save_pdf => ::ordin_service_api::commands::register::SavePdfInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
            register list register_list => ::ordin_service_api::Done => Vec<::ordin_service_api::commands::register::RegisterSummary>, Local, Read, Interactive;
            register create register_create => ::ordin_service_api::commands::register::RegisterCreateInput => ::ordin_service_api::commands::register::RegisterSummary, Local, Change, Interactive;
            register rename register_rename => ::ordin_service_api::commands::register::RegisterRenameInput => ::ordin_service_api::commands::register::RegisterSummary, Local, Change, Interactive;
            register contents register_contents => ::ordin_service_api::commands::register::RegisterContentsInput => ::ordin_service_api::commands::register::RegisterContents, Local, Read, Interactive;
            register delete_register register_delete_register => ::ordin_service_api::commands::register::DeleteRegisterInput => ::ordin_service_api::Done, Local, Change, WaitsForPerson;
            register workspace register_workspace => ::ordin_service_api::commands::register::WorkspaceRegistersInput => ::ordin_service_api::commands::register::WorkspaceRegisters, Local, Read, Interactive;
            register set_workspace register_set_workspace => ::ordin_service_api::commands::register::SetWorkspaceRegistersInput => ::ordin_service_api::commands::register::WorkspaceRegisters, Local, Change, Interactive;
            register copy register_copy => ::ordin_service_api::commands::register::CopyInput => ::ordin_service_api::commands::register::Copied, Local, Change, Interactive;
            register look_at_folder register_look_at_folder => ::ordin_service_api::commands::register::LookAtFolderInput => ::ordin_service_api::commands::register::FolderLook, Local, Read, WaitsForPerson;
            register connect_folder register_connect_folder => ::ordin_service_api::commands::register::ConnectFolderInput => ::ordin_service_api::commands::register::RegisterStatus, Local, Change, WaitsForPerson;
            register stop_sharing register_stop_sharing => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::RegisterStatus, Local, Change, WaitsForPerson;
            register check_shared register_check_shared => ::ordin_service_api::commands::register::RegisterAtInput => ::ordin_service_api::commands::register::RegisterStatus, Local, Read, WaitsForPerson;
            register left_out register_left_out => ::ordin_service_api::commands::register::RegisterAtInput => Vec<::ordin_service_api::commands::register::LeftOutItem>, Local, Read, Interactive;
            register open_shared register_open_shared => ::ordin_service_api::commands::register::OpenSharedInput => ::ordin_service_api::commands::register::RegisterSummary, Local, Change, WaitsForPerson;
            team_knowledge accept_register team_knowledge_accept_register => ::ordin_service_api::commands::register::TeamRegisterInput => ::ordin_service_api::commands::register::RegisterSummary, Local, Change, WaitsForPerson;
            team_knowledge decline_register team_knowledge_decline_register => ::ordin_service_api::commands::register::TeamRegisterInput => ::ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus, Local, Change, Interactive;
        }
    };
}

/// Appends the `minutes` rows to `$extra` when the crate is built with that switch (SVC-MIN-1).
#[cfg(not(feature = "minutes"))]
macro_rules! with_minutes {
    ($d:tt; $($extra:tt)*) => {
        with_register! { $d; $($extra)* }
    };
}

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-1
#[cfg(feature = "minutes")]
macro_rules! with_minutes {
    ($d:tt; $($extra:tt)*) => {
        with_register! {
            $d;
            $($extra)*
            minutes status minutes_status => ::ordin_service_api::commands::minutes::MinutesStatusInput => ::ordin_service_api::commands::minutes::MinutesStatus, Local, Read, Interactive;
            minutes list minutes_list => ::ordin_service_api::commands::minutes::MinutesListInput => ::ordin_service_api::ordin_types::Page<::ordin_service_api::commands::minutes::MinutesSummary>, Local, Read, Interactive;
            minutes get minutes_get => ::ordin_service_api::commands::minutes::MinutesIdInput => ::ordin_service_api::commands::minutes::Minutes, Local, Read, Interactive;
            minutes transcript minutes_transcript => ::ordin_service_api::commands::minutes::MinutesIdInput => ::ordin_service_api::commands::minutes::Transcript, Local, Read, Interactive;
            minutes save_edit minutes_save_edit => ::ordin_service_api::commands::minutes::MinutesSaveEditInput => ::ordin_service_api::commands::minutes::Minutes, Local, Change, Interactive;
            minutes remove minutes_remove => ::ordin_service_api::commands::minutes::MinutesIdInput => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes import minutes_import => ::ordin_service_api::commands::minutes::MinutesWorkspaceInput => ::ordin_service_api::commands::minutes::MinutesJob, Local, Change, WaitsForPerson;
            minutes jobs minutes_jobs => ::ordin_service_api::commands::minutes::MinutesWorkspaceInput => Vec<::ordin_service_api::commands::minutes::MinutesJob>, Local, Read, Interactive;
            minutes cancel_job minutes_cancel_job => ::ordin_service_api::commands::minutes::MinutesJobInput => ::ordin_service_api::commands::minutes::MinutesJob, Local, Change, Interactive;
            minutes retry minutes_retry => ::ordin_service_api::commands::minutes::MinutesJobInput => ::ordin_service_api::commands::minutes::MinutesJob, Local, Change, Interactive;
            minutes give_model_consent minutes_give_model_consent => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes remove_model minutes_remove_model => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes accept_notice minutes_accept_notice => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes change_settings minutes_change_settings => ::ordin_service_api::commands::minutes::MinutesSettingsChange => ::ordin_service_api::commands::minutes::MinutesStatus, Local, Change, Interactive;
            minutes record minutes_record => ::ordin_service_api::commands::minutes::MinutesWorkspaceInput => ::ordin_service_api::commands::minutes::RecordingView, Local, Change, Interactive;
            minutes stop minutes_stop => ::ordin_service_api::commands::minutes::MinutesStopInput => ::ordin_service_api::commands::minutes::MinutesJob, Local, Change, Interactive;
            minutes open_obs minutes_open_obs => ::ordin_service_api::Done => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes save_obs_password minutes_save_obs_password => ::ordin_service_api::commands::minutes::ObsPasswordInput => ::ordin_service_api::Done, Local, Change, Interactive;
            minutes delete_recording minutes_delete_recording => ::ordin_service_api::commands::minutes::MinutesIdInput => ::ordin_service_api::commands::minutes::Minutes, Local, Change, Interactive;
            minutes export minutes_export => ::ordin_service_api::commands::minutes::MinutesExportInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
        }
    };
}

#[cfg(not(feature = "authoring"))]
with_minutes! { $; }

// The agent builder's rows and the return to Ordin (SVC-AB-1, SVC-AB-2), only with `authoring`.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
// spec: ordin-desktop/components/ServiceApi#SVC-AB-2
// spec: ordin-desktop/components/ServiceApi#SVC-AB-5
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
// spec: ordin-desktop/components/ServiceApi#SVC-AB-8
// spec: ordin-desktop/components/ServiceApi#SVC-AB-10
#[cfg(feature = "authoring")]
with_minutes! {
    $;
    authoring descriptions authoring_descriptions => ::ordin_service_api::commands::builder::AuthoringWorkspace => Vec<::ordin_service_api::commands::builder::DescriptionSummary>, Any, Read, Interactive;
    authoring description authoring_description => ::ordin_service_api::commands::builder::DescriptionId => ::ordin_service_api::commands::builder::DescriptionView, Any, Read, Interactive;
    authoring builder_runs authoring_builder_runs => ::ordin_service_api::commands::builder::AuthoringWorkspace => Vec<::ordin_service_api::commands::builder::BuilderRunSummary>, Any, Read, Interactive;
    authoring builder_run authoring_builder_run => ::ordin_service_api::commands::builder::BuilderRunId => ::ordin_service_api::commands::builder::BuilderRunView, Any, Read, Interactive;
    authoring waive authoring_waive => ::ordin_service_api::commands::builder::WaiveInput => ::ordin_service_api::commands::builder::BuilderRunView, Any, Change, Interactive;
    authoring accept_proposal authoring_accept_proposal => ::ordin_service_api::commands::builder::AcceptProposalInput => ::ordin_service_api::commands::builder::BuilderRunView, Any, Change, Interactive;
    authoring save_description authoring_save_description => ::ordin_service_api::commands::builder::SaveDescriptionInput => ::ordin_service_api::commands::SavedCopy, Local, Change, WaitsForPerson;
    authoring add_to_my_agents authoring_add_to_my_agents => ::ordin_service_api::commands::builder::AddToMyAgentsInput => ::ordin_service_api::commands::builder::AddedAgent, Local, Change, Interactive;
    authoring show_run_folder authoring_show_run_folder => ::ordin_service_api::commands::builder::ShowRunFolderInput => ::ordin_service_api::Done, Local, Change, Interactive;
    ordin return_to_ordin ordin_return_to_ordin => ::ordin_service_api::commands::builder::OrdinReturnToOrdinInput => ::ordin_service_api::Done, Any, Change, Interactive;
    ordin held_conversation ordin_held_conversation => ::ordin_service_api::commands::builder::OrdinHeldConversationInput => ::ordin_service_api::commands::builder::HeldConversationView, Any, Read, Interactive;
}
