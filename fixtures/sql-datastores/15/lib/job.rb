# A task, not a migration: it only mentions the call.
ActiveRecord::Base.connection.execute("select 1")
def create_table(name)
  puts name
end
create_table :in_a_task
