-- Migration 0007: Remove retired legacy settings fields from persisted settings JSON
-- so strict `deny_unknown_fields` deserialization succeeds on existing databases.

UPDATE app_documents
SET payload = json_remove(
    payload,
    '$.mcpTimeout',
    '$.preloadKnowledge',
    '$.preloadAnalysis',
    '$.preloadRag',
    '$.preloadPlotter',
    '$.preloadBuilder',
    '$.preloadSummarization'
)
WHERE collection = 'settings'
  AND json_valid(payload);
