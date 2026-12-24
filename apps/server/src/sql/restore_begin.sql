-- The start of the restore's transaction (TeamServer.md TS-WR-5): everything the server's own database
-- user owns is dropped, and the dump's script follows. The list is made before the first drop, and
-- every drop is IF EXISTS, because one drop takes others with it.
BEGIN;
SET LOCAL client_min_messages = warning;
DO $ordin$
DECLARE
    statements text[];
    statement  text;
BEGIN
    WITH me AS (
        SELECT oid FROM pg_catalog.pg_roles WHERE rolname = current_user
    ), extension AS (
        SELECT classid, objid FROM pg_catalog.pg_depend WHERE deptype = 'e'
    ), found AS (
        SELECT 1 AS step, format('DROP SCHEMA IF EXISTS %I CASCADE', n.nspname) AS sql
        FROM pg_catalog.pg_namespace n, me
        WHERE n.nspowner = me.oid AND n.nspname <> 'public' AND n.nspname <> 'information_schema'
          AND n.nspname !~ '^pg_'
          AND NOT EXISTS (SELECT 1 FROM extension e
                          WHERE e.classid = 'pg_catalog.pg_namespace'::regclass AND e.objid = n.oid)
        UNION ALL
        SELECT 2, format('DROP %s IF EXISTS public.%I CASCADE',
                         CASE c.relkind WHEN 'v' THEN 'VIEW' WHEN 'm' THEN 'MATERIALIZED VIEW'
                                        WHEN 'S' THEN 'SEQUENCE' ELSE 'TABLE' END, c.relname)
        FROM pg_catalog.pg_class c, me
        WHERE c.relowner = me.oid AND c.relnamespace = 'public'::regnamespace
          AND c.relkind IN ('r', 'p', 'v', 'm', 'S')
          AND NOT EXISTS (SELECT 1 FROM extension e
                          WHERE e.classid = 'pg_catalog.pg_class'::regclass AND e.objid = c.oid)
        UNION ALL
        SELECT 3, format('DROP ROUTINE IF EXISTS public.%I(%s) CASCADE',
                         p.proname, pg_catalog.pg_get_function_identity_arguments(p.oid))
        FROM pg_catalog.pg_proc p, me
        WHERE p.proowner = me.oid AND p.pronamespace = 'public'::regnamespace
          AND NOT EXISTS (SELECT 1 FROM extension e
                          WHERE e.classid = 'pg_catalog.pg_proc'::regclass AND e.objid = p.oid)
        UNION ALL
        SELECT 4, format('DROP TYPE IF EXISTS public.%I CASCADE', t.typname)
        FROM pg_catalog.pg_type t, me
        WHERE t.typowner = me.oid AND t.typnamespace = 'public'::regnamespace
          AND t.typtype IN ('e', 'd', 'r')
          AND NOT EXISTS (SELECT 1 FROM extension e
                          WHERE e.classid = 'pg_catalog.pg_type'::regclass AND e.objid = t.oid)
    )
    SELECT array_agg(sql ORDER BY step, sql) INTO statements FROM found;
    FOREACH statement IN ARRAY coalesce(statements, '{}') LOOP
        EXECUTE statement;
    END LOOP;
END
$ordin$;
