create table if not exists public.radinblender_projects (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  name text not null default 'Untitled Project',
  scene jsonb not null default '{"format":"radin3d","version":2,"objects":[]}'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint radinblender_project_name_length check (char_length(name) between 1 and 80),
  constraint radinblender_scene_format check (
    jsonb_typeof(scene) = 'object'
    and scene->>'format' = 'radin3d'
    and jsonb_typeof(scene->'objects') = 'array'
    and jsonb_array_length(scene->'objects') <= 2000
  )
);

create index if not exists radinblender_projects_user_updated_idx
  on public.radinblender_projects(user_id, updated_at desc);

create table if not exists public.radinblender_project_versions (
  id uuid primary key default gen_random_uuid(),
  project_id uuid not null references public.radinblender_projects(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  scene jsonb not null,
  created_at timestamptz not null default now()
);

create index if not exists radinblender_versions_project_created_idx
  on public.radinblender_project_versions(project_id, created_at desc);

alter table public.radinblender_projects enable row level security;
alter table public.radinblender_project_versions enable row level security;

drop policy if exists "Owners manage radinblender projects" on public.radinblender_projects;
create policy "Owners manage radinblender projects"
  on public.radinblender_projects for all to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

drop policy if exists "Owners manage radinblender versions" on public.radinblender_project_versions;
create policy "Owners manage radinblender versions"
  on public.radinblender_project_versions for all to authenticated
  using (
    (select auth.uid()) = user_id
    and exists (
      select 1 from public.radinblender_projects p
      where p.id = project_id and p.user_id = (select auth.uid())
    )
  )
  with check (
    (select auth.uid()) = user_id
    and exists (
      select 1 from public.radinblender_projects p
      where p.id = project_id and p.user_id = (select auth.uid())
    )
  );

grant select, insert, update, delete on public.radinblender_projects to authenticated;
grant select, insert, delete on public.radinblender_project_versions to authenticated;

create or replace function public.radinblender_set_updated_at()
returns trigger language plpgsql set search_path = ''
as $$
begin
  new.updated_at = now();
  return new;
end;
$$;

drop trigger if exists radinblender_projects_updated_at on public.radinblender_projects;
create trigger radinblender_projects_updated_at
before update on public.radinblender_projects
for each row execute function public.radinblender_set_updated_at();
