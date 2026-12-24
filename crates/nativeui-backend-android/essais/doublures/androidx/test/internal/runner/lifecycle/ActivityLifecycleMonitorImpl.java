package androidx.test.internal.runner.lifecycle; import androidx.test.runner.lifecycle.*; import android.app.Activity; import java.util.*;
public class ActivityLifecycleMonitorImpl implements ActivityLifecycleMonitor { final Map<Activity,Stage> m=new LinkedHashMap<>(); final List<ActivityLifecycleCallback> cb=new ArrayList<>();
 public void addLifecycleCallback(ActivityLifecycleCallback c){cb.add(c);} public void removeLifecycleCallback(ActivityLifecycleCallback c){cb.remove(c);} public Stage getLifecycleStageOf(Activity a){return m.get(a);}
 public Collection<Activity> getActivitiesInStage(Stage s){List<Activity> r=new ArrayList<>(); for(Map.Entry<Activity,Stage> e:m.entrySet()) if(e.getValue()==s) r.add(e.getKey()); return r;}
 public void signalLifecycleChange(Stage s, Activity a){m.put(a,s); for(ActivityLifecycleCallback c:new ArrayList<>(cb)) c.onActivityLifecycleChanged(a,s);} }
